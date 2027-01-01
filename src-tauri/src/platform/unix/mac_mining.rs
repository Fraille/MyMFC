//! Apple Silicon CPU and Metal workers. The app never resolves a helper through PATH.
pub use super::components::NODE;
use super::components::verify_files;
use crate::{Config, platform::Gpu};
use anyhow::{Context, Result, ensure};
use std::{
    fs::File,
    os::unix::{fs::MetadataExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::Mutex,
};

pub const MINING_AVAILABLE: bool = cfg!(target_arch = "aarch64");
pub const METAL_ID: &str = "apple-metal";
const METAL: &str = "MFCMetalMiner";
const PINS: [(&str, &str); 3] = [
    (
        METAL,
        "6f6d918315f375f899b45a2cdb24dd5c48f11a4e4b243dc8f14ecdb71fd3552a",
    ),
    (
        NODE,
        "474700441ebae09d3cf3c87c85c7a030c94f685ea36a218aa4f89d90ed71d958",
    ),
    (
        "chain-spec.raw.json",
        "2c74a788aabd72f069a0fa6157a0b9ff0154c48cd2e132972d827106ca706dda",
    ),
];

pub fn components_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let bin = exe.parent()?;
    if !bin.ends_with("Contents/MacOS") {
        return None;
    }
    Some(bin.parent()?.join("Resources/mining"))
}

pub fn verify(dir: &Path) -> Result<Vec<File>> {
    ensure!(
        MINING_AVAILABLE && components_dir().as_deref() == Some(dir),
        "Apple Silicon MyMFC.app required"
    );
    // SAFETY: geteuid takes no arguments.
    let user = unsafe { libc::geteuid() };
    for parent in dir.ancestors().take(4) {
        let meta = parent
            .symlink_metadata()
            .context("Build MyMFC with mining components")?;
        ensure!(
            meta.is_dir() && (meta.uid() == user || meta.uid() == 0) && meta.mode() & 0o022 == 0,
            "Unsafe bundle permissions"
        );
    }
    verify_files(dir, &PINS, dir.metadata()?.uid())
}

pub fn validate_device(c: &Config) -> Result<(), String> {
    let expected = if c.cpu { "" } else { METAL_ID };
    if c.gpu != expected
        || (c.cpu && c.devices.hybrid)
        || !c.devices.extra.is_empty()
        || !c.devices.caps.is_empty()
    {
        return Err("Select CPU, Apple GPU or Hybrid.".into());
    }
    Ok(())
}

fn metal_card(temp: f64) -> Gpu {
    Gpu {
        uuid: METAL_ID.into(),
        name: "Apple GPU · Metal".into(),
        compute: "Metal".into(),
        temp: (temp.is_finite() && temp > 0.0 && temp < 150.0).then(|| temp.ceil() as u32),
        ..Gpu::default()
    }
}

fn with_stats(mut card: Gpu, usage: f64, bytes: f64) -> Gpu {
    card.usage = (0.0..=100.)
        .contains(&usage)
        .then_some(usage.round() as u32);
    card.used = (0.0..=1_099_511_627_776.)
        .contains(&bytes)
        .then_some((bytes / 1048576.) as u32);
    card
}

pub fn devices() -> Result<Vec<Gpu>> {
    #[cfg(not(test))]
    let (temp, usage, bytes) = {
        unsafe extern "C" {
            fn mymfc_metal_temperature() -> f64;
            fn mymfc_gpu_stats(usage: *mut f64, bytes: *mut f64);
        }
        let (mut usage, mut bytes) = (f64::NAN, f64::NAN);
        // SAFETY: both output pointers are valid for the call. Missing readings stay NaN.
        unsafe {
            mymfc_gpu_stats(&mut usage, &mut bytes);
            (mymfc_metal_temperature(), usage, bytes)
        }
    };
    #[cfg(test)]
    let (temp, usage, bytes) = (f64::NAN, f64::NAN, f64::NAN);
    Ok(vec![with_stats(metal_card(temp), usage, bytes)])
}

pub fn metal_rate(line: &str) -> Option<(u32, u64)> {
    let (load, rate) = line
        .strip_prefix("MFC_METAL_HASHRATE load=")?
        .split_once(" hps=")?;
    let load = load.parse().ok()?;
    if !matches!(load, 25 | 50 | 75 | 100) {
        return None;
    }
    Some((load, rate.parse().ok()?))
}

pub fn metal_command(dir: &Path, port: &str, gate: &Path) -> Result<Command> {
    ensure!(
        gate.is_absolute() && port.parse::<u16>().is_ok_and(|n| n > 0),
        "Invalid Metal worker parameters"
    );
    let mut cmd = Command::new(dir.join(METAL));
    cmd.arg(port).arg(gate);
    Ok(cmd)
}

// The sentinel owns a private process group. Its only input is a pipe held by
// this Job. EOF (including a parent crash) kills the group, without PID lookup.
pub struct Job(Mutex<Option<Child>>);
impl Job {
    pub fn new() -> Result<Self> {
        ensure!(MINING_AVAILABLE, "Apple Silicon required");
        let guard = Command::new("/bin/sh")
            .env_clear()
            .args(["-c", "read -r unused; kill -KILL 0"])
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        Ok(Self(Mutex::new(Some(guard))))
    }
    pub fn spawn(&self, cmd: &mut Command) -> Result<Child> {
        let dir = components_dir().context("Missing app bundle")?;
        ensure!(
            cmd.get_program() == dir.join(NODE) || cmd.get_program() == dir.join(METAL),
            "Unexpected helper"
        );
        let _files = verify(&dir)?;
        let gate = cmd
            .get_envs()
            .find(|(key, _)| *key == "MFCOIN_MINING_GATE")
            .and_then(|(_, value)| value.map(|v| v.to_owned()));
        cmd.env_clear().current_dir(&dir);
        if let Some(path) = gate {
            cmd.env("MFCOIN_MINING_GATE", path);
        }
        self.launch(cmd)
    }
    fn launch(&self, cmd: &mut Command) -> Result<Child> {
        let mut lock = self.0.lock().unwrap();
        let guard = lock.as_mut().context("Session stopped")?;
        ensure!(guard.try_wait()?.is_none(), "Node supervisor unavailable");
        Ok(cmd
            .stdin(Stdio::null())
            .process_group(guard.id() as i32)
            .spawn()?)
    }
    pub fn check_guard(&self) -> Result<()> {
        let mut lock = self.0.lock().unwrap();
        let guard = lock.as_mut().context("Session stopped")?;
        ensure!(guard.try_wait()?.is_none(), "Node supervisor unavailable");
        Ok(())
    }
    pub fn terminate(&self) {
        if let Some(mut guard) = self.0.lock().unwrap().take() {
            drop(guard.stdin.take());
            let _ = guard.wait();
        }
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        self.terminate();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        os::unix::process::ExitStatusExt,
        time::{Duration, Instant},
    };
    #[test]
    fn pins_match_and_only_one_metal_device_is_allowed() {
        let script = include_str!("../../../../scripts/build-macos-mining.sh");
        for (file, hash) in PINS {
            assert!(script.contains(&format!("{hash}  {file}")));
        }
        assert!(verify(Path::new(".")).is_err());
        let mut c = Config::default();
        assert!(validate_device(&c).is_err());
        c.gpu = METAL_ID.into();
        assert!(validate_device(&c).is_ok());
        c.smart.enabled = true;
        assert!(validate_device(&c).is_ok());
        c.devices.hybrid = true;
        assert!(validate_device(&c).is_ok());
        c.devices.hybrid = false;
        c.devices.extra.push("unknown".into());
        assert!(validate_device(&c).is_err());
        c.devices.extra.clear();
        c.cpu = true;
        assert!(validate_device(&c).is_err());
        c.gpu.clear();
        assert!(validate_device(&c).is_ok());
        c.devices.hybrid = true;
        assert!(validate_device(&c).is_err());
    }
    #[test]
    fn metal_uses_only_local_port_and_absolute_gate() {
        let dir = Path::new("/test bundle");
        let gate = Path::new("/test profile/metal-1");
        let cmd = metal_command(dir, "5050", gate).unwrap();
        assert_eq!(cmd.get_program(), dir.join(METAL));
        assert_eq!(
            cmd.get_args().collect::<Vec<_>>(),
            ["5050", "/test profile/metal-1"]
        );
        for port in ["0", "65536", "https://example.org"] {
            assert!(metal_command(dir, port, gate).is_err());
        }
        assert!(metal_command(dir, "5050", Path::new("relative")).is_err());
    }
    #[test]
    fn metal_reports_only_supported_loads_and_unsigned_rates() {
        assert_eq!(
            metal_rate("MFC_METAL_HASHRATE load=100 hps=0"),
            Some((100, 0))
        );
        for line in [
            "MFC_METAL_SEAL accepted=true",
            "MFC_METAL_HASHRATE load=1 hps=10",
            "MFC_METAL_HASHRATE load=50 hps=-1",
            "MFC_METAL_HASHRATE load=25 hps=42 extra",
        ] {
            assert_eq!(metal_rate(line), None);
        }
    }
    #[test]
    fn utilization_is_independent_of_thermal_safety() {
        let card = with_stats(metal_card(f64::NAN), 37., 3145728.);
        assert_eq!(
            (card.usage, card.used, card.temp),
            (Some(37), Some(3), None)
        );
        for invalid in [-1., f64::NAN, f64::INFINITY] {
            let card = with_stats(metal_card(60.), invalid, invalid);
            assert_eq!((card.usage, card.used, card.temp), (None, None, Some(60)));
        }
        assert_eq!(with_stats(metal_card(60.), 101., 0.).usage, None);
    }
    #[test]
    fn temperature_fails_closed_and_rounds_up() {
        for value in [f64::NAN, f64::INFINITY, -1.0, 0.0, 150.0] {
            assert_eq!(metal_card(value).temp, None);
        }
        assert_eq!(metal_card(81.1).temp, Some(82));
    }
    #[test]
    #[cfg(target_arch = "aarch64")]
    fn supervisor_scopes_shutdown_and_pipe_loss() {
        let job = Job::new().unwrap();
        let mut first = job.launch(Command::new("/bin/sleep").arg("5")).unwrap();
        let mut other = job.launch(Command::new("/bin/sleep").arg("5")).unwrap();
        super::super::stop(&mut first, false);
        assert!(other.try_wait().unwrap().is_none());
        job.check_guard().unwrap();
        let now = Instant::now();
        // Simulate an abrupt loss of the parent without invoking Job::terminate.
        drop(job.0.lock().unwrap().as_mut().unwrap().stdin.take());
        assert_eq!(other.wait().unwrap().signal(), Some(libc::SIGKILL));
        assert!(now.elapsed() < Duration::from_secs(3));
        job.terminate();
        assert!(job.check_guard().is_err());
        assert!(job.launch(&mut Command::new("/usr/bin/true")).is_err());
    }
}
