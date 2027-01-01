use super::Gpu;
use anyhow::{Context, Result, ensure};
mod dialogs;
pub(crate) use dialogs::*;
pub(crate) mod desktop;
mod energy;
pub(crate) use energy::Meter;
use sha2::{Digest, Sha256};
use std::{
    fs::{File, OpenOptions},
    io,
    os::windows::{
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    path::Path,
    process::{Child, Command, Stdio},
    ptr::null,
    thread,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE},
    System::{Console::*, Diagnostics::ToolHelp::*, JobObjects::*, Threading::*},
};

const COMPONENTS: [(&str, &str); 3] = [
    (
        NODE,
        "de93aa62e4b54c87d9e2a090e67f3c828313a625a10a8fcff2cdd86e10e37f32",
    ),
    (
        CUDA,
        "8977066a9a8c2b91ec684a1eaed8d66a640b6b0856867960377a17e3f201cc82",
    ),
    (
        "chain-spec.raw.json",
        "fc7697eafd0d3acc5819a56312f7b337d4060ed4b07af4c596cabbc6179ee89b",
    ),
];

pub(crate) fn database(
    path: &std::path::Path,
    read_only: bool,
) -> anyhow::Result<rusqlite::Connection> {
    if read_only {
        Ok(rusqlite::Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?)
    } else {
        Ok(rusqlite::Connection::open(path)?)
    }
}

pub fn prepare_profile(path: &Path) -> io::Result<()> {
    std::fs::create_dir_all(path)
}

pub fn verify(dir: &Path) -> Result<Vec<File>> {
    COMPONENTS
        .iter()
        .map(|(name, expected)| {
            let path = dir.join(name);
            let mut f = OpenOptions::new()
                .read(true)
                .share_mode(1)
                .open(&path)
                .with_context(|| format!("Missing {name}. Run scripts/install-components.ps1."))?;
            let mut h = Sha256::new();
            let mut buf = [0u8; 65536];
            loop {
                let n = io::Read::read(&mut f, &mut buf)?;
                if n == 0 {
                    break;
                }
                h.update(&buf[..n]);
            }
            ensure!(
                hex::encode(h.finalize()) == *expected,
                "Integrity check failed for {name}"
            );
            Ok(f)
        })
        .collect()
}

pub fn devices() -> Result<Vec<Gpu>> {
    // FreeConsole after a node stop can leave the GUI's inherited stdin invalid.
    super::nvidia::query(
        Command::new(r"C:\Windows\System32\nvidia-smi.exe").creation_flags(CREATE_NO_WINDOW),
    )
}

struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
fn check(v: i32) -> io::Result<()> {
    if v == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
pub struct Job(OwnedHandle);
impl Job {
    pub fn terminate(&self) {
        unsafe {
            TerminateJobObject(self.0.as_raw_handle(), 1);
        }
    }
    pub fn new() -> Result<Self> {
        // Non-inheritable handle. Closing the final handle kills all assigned processes.
        unsafe {
            let handle = CreateJobObjectW(null(), null());
            ensure!(!handle.is_null(), "Cannot create Windows job");
            let job = OwnedHandle::from_raw_handle(handle);
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            check(SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                std::mem::size_of_val(&limits) as u32,
            ))?;
            Ok(Self(job))
        }
    }
    pub fn spawn(&self, cmd: &mut Command) -> Result<Child> {
        let mut child = cmd
            .creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED)
            .stdin(Stdio::null())
            .spawn()?;
        if let Err(e) = self.attach(&child) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e);
        }
        Ok(child)
    }
    fn attach(&self, child: &Child) -> Result<()> {
        // Resume the child's sole thread only after assignment, before any worker code runs.
        unsafe {
            check(AssignProcessToJobObject(
                self.0.as_raw_handle(),
                child.as_raw_handle(),
            ))?;
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
            ensure!(snap != INVALID_HANDLE_VALUE, "Thread snapshot failed");
            let snap = Owned(snap);
            let mut t: THREADENTRY32 = std::mem::zeroed();
            t.dwSize = std::mem::size_of_val(&t) as u32;
            check(Thread32First(snap.0, &mut t))?;
            loop {
                if t.th32OwnerProcessID == child.id() {
                    let th = OpenThread(THREAD_SUSPEND_RESUME, 0, t.th32ThreadID);
                    ensure!(!th.is_null(), "Cannot access worker thread");
                    let th = Owned(th);
                    ensure!(ResumeThread(th.0) != u32::MAX, "Cannot resume worker");
                    return Ok(());
                }
                check(Thread32Next(snap.0, &mut t))?;
            }
        }
    }
}

pub fn stop(child: &mut Child, immediate: bool) {
    if matches!(child.try_wait(), Ok(Some(_))) {
        return;
    }
    // Request graceful node shutdown when a private console can be attached.
    if !immediate && unsafe { AttachConsole(child.id()) } != 0 {
        unsafe {
            if SetConsoleCtrlHandler(None, 1) != 0 && GenerateConsoleCtrlEvent(CTRL_C_EVENT, 0) != 0
            {
                for _ in 0..80 {
                    if matches!(child.try_wait(), Ok(Some(_))) {
                        break;
                    }
                    thread::sleep(Duration::from_millis(100));
                }
            }
            FreeConsole();
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}
pub fn idle_seconds() -> Option<u32> {
    use windows_sys::Win32::{
        System::SystemInformation::GetTickCount,
        UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
    };
    let mut info = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // Only read elapsed time in this Windows session. No input events are collected.
    if unsafe { GetLastInputInfo(&mut info) } == 0 {
        return None;
    }
    let elapsed = unsafe { GetTickCount() }.wrapping_sub(info.dwTime);
    (elapsed <= i32::MAX as u32).then_some(elapsed / 1000)
}
pub const NODE: &str = "mfc-node.exe";
pub const CUDA: &str = "MFCCudaMiner.exe";
pub const MINING_AVAILABLE: bool = true;

#[cfg(not(test))]
pub fn configure_worker(cmd: &mut Command) {
    cmd.creation_flags(CREATE_NO_WINDOW);
}

pub fn local_time() -> Option<super::LocalTime> {
    use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};
    let mut local = SYSTEMTIME::default();
    // SAFETY: valid output buffer, populated synchronously in the current time zone.
    unsafe { GetLocalTime(&mut local) };
    super::LocalTime::new(local.wDayOfWeek, local.wHour, local.wMinute)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verified_programs_match_windows_distribution() {
        assert_eq!(NODE, "mfc-node.exe");
        assert_eq!(CUDA, "MFCCudaMiner.exe");
        let script = include_str!("../../../scripts/install-components.ps1");
        for (name, hash) in COMPONENTS {
            assert!(script.contains(&format!("/{name}' = '{hash}'")));
        }
    }
    #[test]
    fn missing_components() {
        assert!(verify(Path::new("absent-components")).is_err())
    }
    #[test]
    fn sensor_unavailable() {
        let g = crate::platform::nvidia::parse("0, GPU-x, Card, N/A, 14.2, 0, 12, 3000, v1, 8.9")
            .unwrap();
        assert_eq!(g.temp, None);
        assert_eq!(g.watts, Some(14.2))
    }
    #[test]
    fn closing_job_stops_benign_child() {
        let job = Job::new().unwrap();
        let mut child = job
            .spawn(
                Command::new(r"C:\Windows\System32\ping.exe")
                    .args(["-n", "15", "127.0.0.1"])
                    .stdout(Stdio::null()),
            )
            .unwrap();
        thread::sleep(Duration::from_millis(250));
        assert!(child.try_wait().unwrap().is_none());
        // Windows may report success for kill-on-close. Verify actual process lifetime.
        let at = std::time::Instant::now();
        drop(job);
        child.wait().unwrap();
        assert!(at.elapsed() < Duration::from_secs(3));
    }
    #[test]
    fn job_executes_benign_child() {
        let mut child = Job::new()
            .and_then(|job| {
                let mut c = job
                    .spawn(Command::new(r"C:\Windows\System32\whoami.exe").stdout(Stdio::null()))?;
                assert!(c.wait()?.success());
                Ok(c)
            })
            .unwrap();
        assert!(child.try_wait().unwrap().is_some());
    }
}
