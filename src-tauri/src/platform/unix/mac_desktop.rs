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
    fn mymfc_authorize() -> bool;
    fn mymfc_alert(title: *const c_char, body: *const c_char) -> bool;
}

extern "C" fn open_wallet() {
    if let Some(app) = HANDLE.get() {
        crate::show(app);
    }
}

pub fn authorize() -> Result<()> {
    // SAFETY: no arguments, completion is awaited on a blocking worker.
    ensure!(unsafe { mymfc_authorize() }, HELP);
    Ok(())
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
    fn unbundled_tests_cannot_prompt_or_deliver() {
        assert!(authorize().is_err());
        assert!(show("MyMFC", "Offline fixture").is_err());
    }
}
