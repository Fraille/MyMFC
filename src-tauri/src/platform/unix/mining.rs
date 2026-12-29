//! Ubuntu amd64. Only launch helpers from the system-owned component package.
use crate::platform::{Gpu, nvidia};
use anyhow::{Result, ensure};
use std::{
    io,
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::process::CommandExt,
    },
    process::{Child, Command, Stdio},
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

pub const MINING_AVAILABLE: bool = cfg!(target_arch = "x86_64");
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
    fn missing_temperature_is_unknown() {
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

    #[test]
    fn dropping_job_kills_all_survivors_after_one_exit() {
        use std::os::unix::process::ExitStatusExt;
        let job = Job::new().unwrap();
        let mut exited = job.spawn(&mut Command::new("/usr/bin/true")).unwrap();
        let mut survivors = (0..3)
            .map(|_| job.spawn(Command::new("/usr/bin/sleep").arg("5")).unwrap())
            .collect::<Vec<_>>();
        assert!(exited.wait().unwrap().success());
        drop(job);
        for child in &mut survivors {
            assert_eq!(child.wait().unwrap().signal(), Some(libc::SIGKILL));
        }
    }
}
