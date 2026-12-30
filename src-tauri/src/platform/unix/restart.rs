//! The original executable stays alive as a headless supervisor until the
//! replacement WebView confirms its first render. No profile is opened here.
use super::{LIMIT, Package, SIG_LIMIT, filename, stage};
use anyhow::{Result, ensure};
use std::{
    fs,
    io::{Read, Write},
    os::{
        fd::{AsFd, OwnedFd},
        unix::net::UnixStream,
    },
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[cfg(target_os = "macos")]
#[path = "replace_mac.rs"]
mod native;
#[cfg(target_os = "linux")]
#[path = "replace_linux.rs"]
mod native;

const WORKER: &str = "--update-supervisor-v1";
const PROBE: &str = "--update-startup-v1";
const VERSION: &str = env!("CARGO_PKG_VERSION");
fn flag(arg: &str) -> bool {
    std::env::args_os().nth(1).is_some_and(|a| a == arg)
}
pub fn supervisor_requested() -> bool {
    flag(WORKER)
}
pub fn startup(mut config: serde_json::Value) -> serde_json::Value {
    for (arg, status) in [
        (PROBE, "checking"),
        ("--update-restored", "restored"),
        ("--update-failed", "failed"),
    ] {
        if flag(arg) {
            config["updateStatus"] = status.into();
        }
    }
    config
}

fn channel() -> Result<UnixStream> {
    Ok(UnixStream::from(
        std::io::stdin().as_fd().try_clone_to_owned()?,
    ))
}
pub fn ready() {
    if flag(PROBE)
        && let Ok(mut socket) = channel()
    {
        let _ = socket.write_all(format!("{VERSION}\n").as_bytes());
    }
}
fn command(path: &std::path::Path, flag: &str, stream: UnixStream) -> Command {
    let mut cmd = Command::new(path);
    cmd.arg(flag).stdin(Stdio::from(OwnedFd::from(stream)));
    cmd
}

pub(super) fn launch(pkg: &Package) -> Result<UnixStream> {
    let (mut socket, peer) = UnixStream::pair()?;
    socket.set_read_timeout(Some(Duration::from_secs(300)))?;
    socket.set_write_timeout(Some(Duration::from_secs(60)))?;
    let mut child = command(&std::env::current_exe()?, WORKER, peer).spawn()?;
    thread::spawn(move || {
        let _ = child.wait();
    });
    for field in [
        pkg.tag.as_bytes(),
        pkg.signature.as_bytes(),
        pkg.bytes.as_slice(),
    ] {
        socket.write_all(&(field.len() as u64).to_be_bytes())?;
        socket.write_all(field)?;
    }
    let mut ack = [0];
    socket.read_exact(&mut ack)?;
    ensure!(ack == [1], "Preparation failed");
    Ok(socket)
}

fn field(socket: &mut impl Read, limit: u64) -> Result<Vec<u8>> {
    let mut len = [0; 8];
    socket.read_exact(&mut len)?;
    let n = u64::from_be_bytes(len);
    ensure!((1..=limit).contains(&n), "Bad update frame");
    let mut data = vec![0; n as usize];
    socket.read_exact(&mut data)?;
    Ok(data)
}

pub fn run() -> Result<()> {
    let mut socket = channel()?;
    socket.set_read_timeout(Some(Duration::from_secs(60)))?;
    let pkg = Package {
        tag: String::from_utf8(field(&mut socket, 64)?)?,
        signature: String::from_utf8(field(&mut socket, SIG_LIMIT)?)?,
        bytes: field(&mut socket, LIMIT)?,
    };
    pkg.verify(&format!("v{VERSION}"))?;
    let exe = std::env::current_exe()?;
    let mut plan = native::Plan::prepare(&exe, &pkg)?;
    let target = pkg.tag[1..].to_owned();
    drop(pkg);
    // The parent still owns instance.lock. An interrupted preparation cannot install.
    let parent = unsafe { libc::getppid() };
    socket.write_all(&[1])?;
    let mut commit = [0];
    socket.read_exact(&mut commit)?;
    ensure!(commit == [2], "Cancelled");
    drop(socket);
    let deadline = Instant::now() + Duration::from_secs(30);
    while unsafe { libc::getppid() } == parent {
        ensure!(Instant::now() < deadline, "Parent still running");
        thread::sleep(Duration::from_millis(100));
    }
    match transact(&mut plan, || probe(&exe, &target, Duration::from_secs(60))) {
        Outcome::Updated => Ok(()),
        outcome => {
            let flag = if outcome == Outcome::Restored {
                "--update-restored"
            } else {
                "--update-failed"
            };
            Command::new(exe).arg(flag).stdin(Stdio::null()).spawn()?;
            Ok(())
        }
    }
}

trait Replace {
    fn apply(&mut self) -> Result<()>;
    fn restore(&mut self) -> Result<()>;
}
#[derive(Debug, PartialEq)]
enum Outcome {
    Updated,
    Restored,
    Failed,
}
fn transact(plan: &mut impl Replace, start: impl FnOnce() -> Result<()>) -> Outcome {
    if plan.apply().and_then(|()| start()).is_ok() {
        Outcome::Updated
    } else if plan.restore().is_ok() {
        Outcome::Restored
    } else {
        Outcome::Failed
    }
}

fn probe(exe: &std::path::Path, target: &str, timeout: Duration) -> Result<()> {
    let (mut socket, peer) = UnixStream::pair()?;
    socket.set_read_timeout(Some(timeout))?;
    let mut child = command(exe, PROBE, peer).spawn()?;
    let target = format!("{target}\n");
    let mut reply = vec![0; target.len()];
    if socket.read_exact(&mut reply).is_ok() && reply == target.as_bytes() {
        thread::sleep(Duration::from_secs(2));
        if child.try_wait()?.is_none() {
            return Ok(());
        }
    }
    let _ = child.kill();
    child.wait()?;
    anyhow::bail!("New version did not start")
}

#[cfg(all(test, target_os = "macos"))]
#[path = "replace_linux.rs"]
mod linux_fixture;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_frames_reject_truncation_and_overflow() {
        assert!(field(&mut &0_u64.to_be_bytes()[..], 64).is_err());
        assert!(field(&mut &65_u64.to_be_bytes()[..], 64).is_err());
        assert!(field(&mut &2_u64.to_be_bytes()[..], 64).is_err());
    }

    struct Fake {
        fail_install: bool,
        fail_restore: bool,
        restores: usize,
    }
    impl Replace for Fake {
        fn apply(&mut self) -> Result<()> {
            ensure!(!self.fail_install, "install");
            Ok(())
        }
        fn restore(&mut self) -> Result<()> {
            self.restores += 1;
            ensure!(!self.fail_restore, "restore");
            Ok(())
        }
    }
    #[test]
    fn rollback_on_install_or_startup_failure_only() {
        let mut plan = Fake {
            fail_install: false,
            fail_restore: false,
            restores: 0,
        };
        assert_eq!(transact(&mut plan, || Ok(())), Outcome::Updated);
        assert_eq!(plan.restores, 0);
        assert_eq!(
            transact(&mut plan, || anyhow::bail!("no WebView")),
            Outcome::Restored
        );
        plan.fail_install = true;
        assert_eq!(
            transact(&mut plan, || panic!("must not launch")),
            Outcome::Restored
        );
        plan.fail_restore = true;
        assert_eq!(
            transact(&mut plan, || panic!("must not launch")),
            Outcome::Failed
        );
        assert_eq!(plan.restores, 3);
    }

    #[test]
    fn unsuccessful_child_is_reaped() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("fixture");
        for body in [
            "exit 1",
            "exec /bin/sleep 5",
            "echo '1.2.30' >&0; exec /bin/sleep 5",
        ] {
            fs::write(&exe, format!("#!/bin/sh\n{body}\n")).unwrap();
            fs::set_permissions(&exe, fs::Permissions::from_mode(0o700)).unwrap();
            let start = Instant::now();
            assert!(probe(&exe, "1.2.3", Duration::from_millis(150)).is_err());
            assert!(start.elapsed() < Duration::from_secs(4));
        }
    }

    #[test]
    fn successful_start_requires_exact_version_and_liveness() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("fixture");
        fs::write(&exe, "#!/bin/sh\necho '1.2.3' >&0\nexec /bin/sleep 3\n").unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o700)).unwrap();
        probe(&exe, "1.2.3", Duration::from_secs(2)).unwrap();
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn linux_adapter_rejects_noninstalled_path_before_network_or_elevation() {
        let pkg = Package {
            tag: "v1.0.0".into(),
            bytes: vec![],
            signature: String::new(),
        };
        assert!(linux_fixture::Plan::prepare(std::path::Path::new("/tmp/fixture"), &pkg).is_err());
    }
}
