//! Desktop wallets and shared Unix profile rules. Linux mining uses separately verified native helpers.
use super::LocalTime;
mod database;
#[cfg(target_os = "macos")]
pub(crate) mod migration;
use anyhow::Result;
pub(crate) use database::{database, prepare_databases};
use std::{fs::File, os::unix::fs::OpenOptionsExt, path::Path};

#[cfg(any(target_os = "linux", target_os = "macos", test))]
fn wallet_command(command: &str) -> bool {
    matches!(
        command,
        "local_accounts"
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

#[cfg(any(target_os = "macos", test))]
pub fn macos_command(command: &str) -> bool {
    wallet_command(command)
        || matches!(
            command,
            "configuration"
                | "check_updates"
                | "download_update"
                | "install_update"
                | "update_ready"
                | "save_tray"
                | "integrity"
                | "save"
                | "start"
                | "stop"
                | "clear_logs"
                | "local_analytics"
                | "export_analytics"
                | "history"
                | "preferences"
                | "save_notifications"
                | "notification_privacy"
                | "test_notification"
                | "snapshot"
                | "public_data"
                | "external"
                | "wallet_contacts"
                | "watch_accounts"
                | "receive_qr"
                | "wallet_activity"
        )
}

#[cfg(any(target_os = "linux", test))]
pub fn linux_command(command: &str) -> bool {
    wallet_command(command)
        || matches!(
            command,
            "configuration"
                | "check_updates"
                | "download_update"
                | "install_update"
                | "update_ready"
                | "save_tray"
                | "preferences"
                | "save_notifications"
                | "notification_privacy"
                | "test_notification"
                | "snapshot"
                | "integrity"
                | "save"
                | "start"
                | "stop"
                | "clear_logs"
                | "local_analytics"
                | "export_analytics"
                | "history"
                | "public_data"
                | "external"
                | "wallet_contacts"
                | "watch_accounts"
                | "receive_qr"
                | "wallet_activity"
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

#[cfg(any(target_os = "linux", target_os = "macos", test))]
mod components;
#[cfg(target_os = "macos")]
mod mac_mining;
#[cfg(target_os = "macos")]
pub(crate) use mac_mining::*;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn stop(child: &mut std::process::Child, immediate: bool) {
    use std::{
        thread,
        time::{Duration, Instant},
    };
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

#[cfg(target_os = "linux")]
mod mining;
#[cfg(target_os = "linux")]
pub(crate) use components::*;
#[cfg(target_os = "linux")]
pub(crate) use mining::*;
#[cfg(any(target_os = "linux", target_os = "macos", test))]
mod idle;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(crate) use idle::idle_seconds;
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn idle_seconds() -> Option<u32> {
    None
}
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
mod unavailable {
    use super::*;
    use crate::platform::Gpu;
    use anyhow::bail;
    use std::process::{Child, Command};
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
}
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(crate) use unavailable::*;
mod energy;
pub use energy::Meter;

#[tauri::command]
pub fn save_tray(rig: crate::App, enabled: bool) -> Result<(), String> {
    persist_tray(&rig, enabled)
}

pub(crate) fn persist_tray(rig: &crate::Rig, enabled: bool) -> Result<(), String> {
    if enabled && !rig.tray_available() {
        return Err("Background controls unavailable.".into());
    }
    let mut current = rig.config.lock().unwrap();
    let mut next = current.clone();
    next.tray = enabled;
    rig.store
        .lock()
        .unwrap()
        .save(&next)
        .map_err(|_| "Could not save background settings.")?;
    *current = next;
    Ok(())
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
pub fn configure_worker(_: &mut std::process::Command) {}

#[cfg(target_os = "macos")]
mod appkit;
#[cfg(target_os = "linux")]
mod dialogs;
#[cfg(target_os = "macos")]
pub(crate) use appkit::*;
#[cfg(target_os = "linux")]
pub(crate) use dialogs::*;

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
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
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(crate) use unsupported::*;

pub fn restrict_backup_read(o: &mut std::fs::OpenOptions) {
    use std::os::unix::fs::OpenOptionsExt;
    o.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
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

#[cfg(target_os = "linux")]
pub mod desktop;
#[cfg(target_os = "macos")]
#[path = "unix/mac_desktop.rs"]
pub mod desktop;
#[cfg(all(test, not(target_os = "linux")))]
#[path = "unix/desktop.rs"]
mod desktop_tests;
#[cfg(any(target_os = "linux", test))]
pub mod tray;
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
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
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn background_preference_only_changes_tray_and_requires_a_live_host() {
        let rig = crate::Rig::new(
            Default::default(),
            File::open("/dev/null").unwrap(),
            crate::Store::open(Path::new(":memory:")).unwrap(),
        )
        .unwrap();
        let available = |ready| {
            #[cfg(target_os = "macos")]
            rig.menu_ready
                .store(ready, std::sync::atomic::Ordering::Release);
            #[cfg(target_os = "linux")]
            rig.tray
                .lock()
                .unwrap()
                .update(ready, std::time::Instant::now());
        };
        assert!(persist_tray(&rig, true).is_err());
        available(true);
        assert!(!rig.use_tray());
        let mut expected = rig.config.lock().unwrap().clone();
        rig.live.lock().unwrap().begin(&expected).unwrap();
        persist_tray(&rig, true).unwrap();
        expected.tray = true;
        assert!(rig.use_tray());
        assert!(rig.store.lock().unwrap().config().unwrap() == expected);
        assert!(!rig.cancelled());
        available(false);
        assert!(!rig.use_tray());
        available(true);
        assert!(rig.use_tray());
        available(false);
        persist_tray(&rig, false).unwrap();
        expected.tray = false;
        assert!(rig.store.lock().unwrap().config().unwrap() == expected);
        assert!(!rig.cancelled());
        available(true);
        persist_tray(&rig, true).unwrap();
        assert!(rig.begin_quit());
        assert!(!rig.use_tray());
    }

    #[test]
    fn macos_wallet_boundary() {
        for name in [
            "preferences",
            "save_notifications",
            "notification_privacy",
            "test_notification",
            "save_tray",
            "start",
            "stop",
            "integrity",
            "save",
            "history",
            "local_analytics",
            "export_analytics",
            "clear_logs",
        ] {
            assert!(macos_command(name));
        }
        assert!(linux_command("save_tray"));
        for name in [
            "local_accounts",
            "new_phrase",
            "preview_phrase",
            "save_local_account",
            "check_local_account",
            "change_local_password",
            "export_backup",
            "choose_backup",
            "inspect_backup",
            "restore_backup",
            "forget_backup",
            "review_transfer",
            "cancel_transfer",
            "confirm_transfer",
            "transfer_status",
            "watch_accounts",
            "wallet_activity",
            "wallet_contacts",
            "receive_qr",
            "public_data",
        ] {
            assert!(macos_command(name) && linux_command(name));
        }
        for name in ["check_updates", "download_update", "install_update"] {
            assert!(macos_command(name) && linux_command(name));
        }
        for name in ["show_notification", "unknown"] {
            assert!(!macos_command(name));
        }
    }
    #[test]
    fn linux_ipc_allows_preferences_but_blocks_arbitrary_alerts() {
        for name in [
            "preferences",
            "save_notifications",
            "notification_privacy",
            "test_notification",
            "start",
            "stop",
            "save",
            "integrity",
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
        for name in ["show_notification", "unrecognized"] {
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
    fn no_unverified_helpers_or_fabricated_samples() {
        assert!(verify(Path::new(".")).is_err());

        #[cfg(not(target_os = "linux"))]
        assert!(idle_seconds().is_none());
        assert!(Meter::new().sample(&mut []).is_none());
        #[cfg(not(target_os = "linux"))]
        assert!(desktop::show("Test", "").is_err());
    }
}
