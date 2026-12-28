//! Ubuntu amd64. Only launch helpers from the system-owned component package.
use crate::platform::{Gpu, nvidia};
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, Read},
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::{
            fs::{MetadataExt, OpenOptionsExt},
            process::CommandExt,
        },
    },
    path::Path,
    process::{Child, Command, Stdio},
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

pub const MINING_AVAILABLE: bool = cfg!(target_arch = "x86_64");
pub const COMPONENT_DIR: &str = "/usr/lib/mymfc/mining/1.10.2";
pub const NODE: &str = "mfc-node";
pub const CUDA: &str = "MFCCudaMiner";
const PINS: [(&str, &str); 3] = [
    (
        NODE,
        "4881272b432799789d08ea931d8f130fcebfb114e25d627109d1d0d65d0985b8",
    ),
    (
        CUDA,
        "5319c10cdc617c75064be8cd64e6b6100788aaab3937100af8cd432277c43225",
    ),
    (
        "chain-spec.raw.json",
        "2c74a788aabd72f069a0fa6157a0b9ff0154c48cd2e132972d827106ca706dda",
    ),
];

fn check(mut file: File, expected: &str) -> Result<File> {
    let mut hash = Sha256::new();
    let mut buf = [0; 65536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    ensure!(
        hex::encode(hash.finalize()) == expected,
        "Component checksum mismatch"
    );
    Ok(file)
}
pub fn verify(dir: &Path) -> Result<Vec<File>> {
    ensure!(
        MINING_AVAILABLE && dir == Path::new(COMPONENT_DIR),
        "Linux amd64 components required"
    );
    for parent in dir.ancestors() {
        let meta = parent
            .symlink_metadata()
            .context("Install mymfc-mining 1.10.2")?;
        ensure!(
            meta.is_dir() && meta.uid() == 0 && meta.mode() & 0o022 == 0,
            "Unsafe component directory"
        );
    }
    PINS.iter()
        .map(|&(name, expected)| {
            let f = File::options()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(dir.join(name))
                .with_context(|| format!("Missing {name}"))?;
            let meta = f.metadata()?;
            ensure!(
                meta.is_file()
                    && meta.uid() == 0
                    && meta.mode() & 0o6022 == 0
                    && (name.ends_with(".json") || meta.mode() & 1 != 0),
                "Unsafe permissions for {name}"
            );
            check(f, expected).with_context(|| format!("Integrity check failed for {name}"))
        })
        .collect()
}
pub fn devices() -> Result<Vec<Gpu>> {
    nvidia::query(Command::new("/usr/bin/nvidia-smi").env("LC_ALL", "C"))
}

// A pidfd cannot signal an unrelated process after PID reuse.
#[derive(Default)]
struct Workers {
    stopped: bool,
    handles: Vec<OwnedFd>,
}
pub struct Job(Mutex<Workers>);
impl Job {
    pub fn new() -> Result<Self> {
        ensure!(MINING_AVAILABLE, "Unsupported CPU architecture");
        Ok(Self(Mutex::default()))
    }
    pub fn spawn(&self, cmd: &mut Command) -> Result<Child> {
        let mut workers = self.0.lock().unwrap();
        ensure!(!workers.stopped, "Session stopped");
        let parent = std::process::id() as libc::pid_t;
        cmd.stdin(Stdio::null())
            .env_remove("LD_PRELOAD")
            .env_remove("LD_LIBRARY_PATH")
            .env_remove("LD_AUDIT");
        // SAFETY: only async-signal-safe syscalls before exec. Check for parent death during setup.
        unsafe {
            cmd.pre_exec(move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL, 0, 0, 0) != 0 {
                    return Err(io::Error::last_os_error());
                }
                if libc::getppid() != parent {
                    return Err(io::Error::from_raw_os_error(libc::ESRCH));
                }
                Ok(())
            });
        }
        let mut child = cmd.spawn()?;
        // SAFETY: child remains unreaped and owned here.
        let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, child.id(), 0) as i32 };
        if fd < 0 {
            let err = io::Error::last_os_error();
            let _ = child.kill();
            let _ = child.wait();
            return Err(err.into());
        }
        // SAFETY: successful pidfd_open returns a new owned descriptor.
        workers.handles.push(unsafe { OwnedFd::from_raw_fd(fd) });
        Ok(child)
    }
    pub fn terminate(&self) {
        let mut workers = self.0.lock().unwrap();
        workers.stopped = true;
        for fd in workers.handles.drain(..) {
            // SAFETY: each descriptor is still owned. Already exited workers need no signal.
            unsafe {
                libc::syscall(
                    libc::SYS_pidfd_send_signal,
                    fd.as_raw_fd(),
                    libc::SIGKILL,
                    std::ptr::null::<libc::siginfo_t>(),
                    0,
                );
            }
        }
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        self.terminate()
    }
}
pub fn stop(child: &mut Child, immediate: bool) {
    if !immediate && matches!(child.try_wait(), Ok(None)) {
        // SAFETY: caller exclusively owns the unreaped child.
        unsafe {
            libc::kill(child.id() as i32, libc::SIGINT);
        }
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(10) {
            if matches!(child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pins_and_integrity() {
        let script = include_str!("../../../../scripts/build-linux-components.sh");
        for (name, hash) in PINS {
            assert!(script.contains(&format!("{hash}  {name}")));
        }
        assert!(check(File::open("/dev/null").unwrap(), PINS[0].1).is_err());
        assert!(
            nvidia::parse("0, GPU-x, Test, N/A, 10, 0, 12, 3000, v1, 8.9")
                .unwrap()
                .temp
                .is_none()
        );
    }
    #[test]
    fn shutdown_is_scoped() {
        let job = Job::new().unwrap();
        let spawn = || job.spawn(Command::new("/usr/bin/sleep").arg("20"));
        let mut node = spawn().unwrap();
        let mut gpu = spawn().unwrap();
        stop(&mut node, false);
        assert!(gpu.try_wait().unwrap().is_none());
        job.terminate();
        assert!(spawn().is_err());
        assert!(!gpu.wait().unwrap().success());
    }
}
