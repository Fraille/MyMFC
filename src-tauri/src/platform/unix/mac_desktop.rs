//! macOS menu bar and Notification Center. No user-provided alert text crosses IPC.
use crate::Rig;
use anyhow::{Result, ensure};
use std::{
    ffi::{CString, c_char},
    sync::{Arc, OnceLock, atomic::Ordering},
};
use tauri::Manager;

pub const HELP: &str = "Check System Settings → Notifications → MyMFC and allow notifications. Use the bundled MyMFC.app.";
static HANDLE: OnceLock<tauri::AppHandle> = OnceLock::new();

unsafe extern "C" {
    fn mymfc_observe_minimize(window: *mut std::ffi::c_void, callback: extern "C" fn());
    fn mymfc_init_alerts(open: extern "C" fn());
    fn mymfc_notification_status() -> i32;
    fn mymfc_authorize() -> bool;
    fn mymfc_alert(title: *const c_char, body: *const c_char) -> bool;
}

extern "C" fn open_wallet() {
    if let Some(app) = HANDLE.get() {
        crate::show(app);
    }
}

// Serialize prompts from startup checks, the feed and the test button.
// Return whether macOS has enabled on-screen alerts.
fn permission(status: impl Fn() -> i32, request: impl FnOnce() -> bool) -> Result<bool> {
    let mut state = status();
    if state == 0 {
        let granted = request();
        state = status();
        ensure!(
            granted || state != 0,
            "macOS could not request permission. Check System Settings → Notifications → MyMFC and retry."
        );
    }
    match state {
        2 => Ok(true),
        3 => Ok(false),
        1 => anyhow::bail!(
            "Notifications are off. Enable Allow Notifications in System Settings → Notifications → MyMFC."
        ),
        -2 => anyhow::bail!("Open the bundled MyMFC.app to use notifications."),
        _ => anyhow::bail!("Could not read macOS notification settings. Reopen MyMFC and retry."),
    }
}

pub fn authorize() -> Result<bool> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK.lock().unwrap();
    // SAFETY: no arguments, completion is awaited on a blocking worker.
    permission(
        || unsafe { mymfc_notification_status() },
        || unsafe { mymfc_authorize() },
    )
}

pub fn show(title: &str, body: &str) -> Result<()> {
    let title = CString::new(title)?;
    let body = CString::new(body)?;
    // SAFETY: both strings live through the call and are copied by the bridge.
    ensure!(unsafe { mymfc_alert(title.as_ptr(), body.as_ptr()) }, HELP);
    Ok(())
}

pub fn install(app: &tauri::AppHandle) -> Result<()> {
    let _ = HANDLE.set(app.clone());
    // SAFETY: setup runs on the main thread and the callback lives for the process.
    unsafe { mymfc_init_alerts(open_wallet) };
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| anyhow::anyhow!("Missing main window"))?;
    // SAFETY: the observer is scoped to the main NSWindow. Both callbacks live for the process.
    unsafe { mymfc_observe_minimize(window.ns_window()?, minimized) };
    crate::install_tray(app)
}

extern "C" fn minimized() {
    if let Some(app) = HANDLE.get() {
        let rig = app.state::<Arc<Rig>>();
        if rig.use_tray() {
            crate::hide_to_tray(app);
        } else {
            rig.wallet_epoch.fetch_add(1, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prompt_only_for_undecided_permission() {
        for (state, banners) in [(2, true), (3, false)] {
            assert_eq!(permission(|| state, || unreachable!()).unwrap(), banners);
        }
        for state in [-2, -1, 1] {
            assert!(permission(|| state, || unreachable!()).is_err());
        }
        let status = std::cell::Cell::new(0);
        assert!(
            permission(
                || status.get(),
                || {
                    status.set(2);
                    true
                }
            )
            .unwrap()
        );
        assert!(permission(|| 0, || false).is_err());
    }
    #[test]
    fn unbundled_tests_cannot_prompt_or_deliver() {
        assert!(authorize().is_err());
        assert!(show("MyMFC", "Offline fixture").is_err());
    }
}
