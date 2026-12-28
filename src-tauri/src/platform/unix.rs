//! Linux and macOS development backend. No trusted mining binaries or native
//! wallet prompts yet. Reject requests before launching processes or signing.
use super::{Gpu, LocalTime};
use anyhow::{Result, bail};
use std::{
    fs::File,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::{Child, Command},
};

pub const MINING_AVAILABLE: bool = false;
const MINING_ERROR: &str = "Mining components are unavailable on this platform.";
pub const NODE: &str = "mfc-node";
pub const CUDA: &str = "MFCCudaMiner";

pub fn verify(_: &Path) -> Result<Vec<File>> {
    bail!(MINING_ERROR)
}
pub fn devices() -> Result<Vec<Gpu>> {
    bail!("GPU monitoring unavailable on this platform.")
}
pub fn idle_seconds() -> Option<u32> {
    None
}

pub struct Job(());
impl Job {
    pub fn new() -> Result<Self> {
        bail!(MINING_ERROR)
    }
    pub fn spawn(&self, _: &mut Command) -> Result<Child> {
        bail!(MINING_ERROR)
    }
    pub fn terminate(&self) {}
}
pub fn stop(child: &mut Child, _: bool) {
    let _ = child.kill();
    let _ = child.wait();
}

pub struct Meter;
impl Meter {
    pub fn new() -> Self {
        Self
    }
    pub fn sample(&mut self) -> Option<(f64, f64)> {
        None
    }
}

pub fn local_time() -> Option<LocalTime> {
    let mut local = std::mem::MaybeUninit::uninit();
    // SAFETY: time accepts null, localtime_r writes to caller-owned storage.
    // Read it only after a successful conversion. Re-evaluate DST on each call.
    let t = unsafe {
        let now = libc::time(std::ptr::null_mut());
        if now == -1 || libc::localtime_r(&now, local.as_mut_ptr()).is_null() {
            return None;
        }
        local.assume_init()
    };
    LocalTime::new(
        t.tm_wday.try_into().ok()?,
        t.tm_hour.try_into().ok()?,
        t.tm_min.try_into().ok()?,
    )
}

#[cfg(not(test))]
pub fn configure_worker(_: &mut Command) {}

pub struct DialogOwner(());
pub fn dialog_owner(_: &tauri::WebviewWindow) -> Result<DialogOwner, String> {
    Err("Native wallet dialogs unavailable on this platform.".into())
}
pub fn confirm_payment(_: DialogOwner, _: &str) -> bool {
    false
}
pub fn choose_backup_path(_: DialogOwner, _: bool) -> Result<Option<PathBuf>, String> {
    Err("Native file picker unavailable.".into())
}
pub fn create_backup(path: &Path) -> std::io::Result<File> {
    File::options()
        .create_new(true)
        .read(true)
        .write(true)
        .mode(0o600)
        .open(path)
}
pub fn protect_screen(_: &tauri::WebviewWindow, enabled: bool) -> Result<(), String> {
    if enabled {
        Err("Capture protection unavailable.".into())
    } else {
        Ok(())
    }
}

pub mod desktop {
    pub const HELP: &str = "Desktop notifications unavailable on this platform.";
    pub fn show(_: &str, _: &str) -> anyhow::Result<()> {
        anyhow::bail!(HELP)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_native_helpers_or_fabricated_samples() {
        assert!(verify(Path::new(".")).is_err());
        assert!(Job::new().is_err());
        assert!(!confirm_payment(DialogOwner(()), "Test"));
        assert!(choose_backup_path(DialogOwner(()), false).is_err());
        assert!(devices().is_err());
        assert!(idle_seconds().is_none());
        assert!(Meter::new().sample().is_none());
        assert!(desktop::show("Test", "").is_err());
    }
}
