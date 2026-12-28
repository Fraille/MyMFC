//! Linux wallet and shared Unix profile rules. Mining remains unavailable.
use super::{Gpu, LocalTime};
use anyhow::{Result, bail};
use std::{
    fs::File,
    os::unix::fs::OpenOptionsExt,
    path::Path,
    process::{Child, Command},
};

#[cfg(target_os = "linux")]
pub fn linux_command(command: &str) -> bool {
    matches!(
        command,
        "configuration"
            | "snapshot"
            | "history"
            | "public_data"
            | "external"
            | "wallet_contacts"
            | "watch_accounts"
            | "receive_qr"
            | "wallet_activity"
            | "local_accounts"
            | "new_phrase"
            | "preview_phrase"
            | "save_local_account"
            | "check_local_account"
            | "change_local_password"
            | "export_backup"
            | "choose_backup"
            | "inspect_backup"
            | "restore_backup"
            | "forget_backup"
            | "review_transfer"
            | "cancel_transfer"
            | "confirm_transfer"
            | "transfer_status"
    )
}

pub fn prepare_profile(path: &Path) -> Result<()> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)?;
    // WebKit can create the data directory before setup, using the user's umask.
    // Tighten only our own directory, via the checked descriptor, never a link.
    let dir = File::options()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(path)?;
    let meta = dir.metadata()?;
    // SAFETY: geteuid takes no arguments and has no preconditions.
    anyhow::ensure!(
        meta.uid() == unsafe { libc::geteuid() } && meta.mode() & 0o022 == 0,
        "MyMFC requires a private data directory owned by the current user."
    );
    if meta.mode() & 0o077 != 0 {
        dir.set_permissions(std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

// Set before WebKit starts threads or creates its profile and local storage.
pub fn restrict_new_files() {
    // SAFETY: this is the sole startup call before any app-owned threads.
    unsafe {
        libc::umask(0o077);
    }
}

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

#[cfg(target_os = "linux")]
mod dialogs;
#[cfg(target_os = "linux")]
pub(crate) use dialogs::*;

#[cfg(not(target_os = "linux"))]
mod unsupported {
    use super::*;
    use std::path::PathBuf;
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
}
#[cfg(not(target_os = "linux"))]
pub(crate) use unsupported::*;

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
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_ipc_allows_wallet_but_blocks_mining_and_updates() {
        for name in [
            "wallet_contacts",
            "watch_accounts",
            "receive_qr",
            "wallet_activity",
            "new_phrase",
            "save_local_account",
            "local_accounts",
            "preview_phrase",
            "change_local_password",
            "export_backup",
            "restore_backup",
            "review_transfer",
            "confirm_transfer",
            "choose_backup",
            "check_local_account",
            "transfer_status",
        ] {
            assert!(linux_command(name));
        }
        for name in ["start", "install_update", "unrecognized"] {
            assert!(!linux_command(name));
        }
    }
    #[test]
    fn webkit_profile_is_private_and_symlinks_are_rejected() {
        use std::{
            fs,
            os::unix::fs::{PermissionsExt, symlink},
        };
        let root = std::env::temp_dir().join(format!(
            "mymfc-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o755)).unwrap();
        prepare_profile(&root).unwrap();
        assert_eq!(root.metadata().unwrap().permissions().mode() & 0o777, 0o700);
        let link = root.join("link");
        symlink(&root, &link).unwrap();
        assert!(prepare_profile(&link).is_err());
        fs::remove_file(link).unwrap();
        fs::remove_dir(root).unwrap();
    }
    #[test]
    fn no_native_helpers_or_fabricated_samples() {
        assert!(verify(Path::new(".")).is_err());
        assert!(Job::new().is_err());
        assert!(devices().is_err());
        assert!(idle_seconds().is_none());
        assert!(Meter::new().sample().is_none());
        assert!(desktop::show("Test", "").is_err());
    }
}
