//! macOS menu bar and Notification Center. No user-provided alert text crosses IPC.
use crate::{App, Rig};
use anyhow::{Result, ensure};
use std::{
    ffi::{CString, c_char},
    sync::{Arc, OnceLock, atomic::Ordering},
};
use tauri::{Manager, menu::MenuBuilder, tray::TrayIconBuilder};

pub const HELP: &str = "Check System Settings → Notifications → MyMFC and allow notifications. Use the bundled MyMFC.app.";
static HANDLE: OnceLock<tauri::AppHandle> = OnceLock::new();

unsafe extern "C" {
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

#[tauri::command]
pub fn save_tray(rig: App, enabled: bool) -> Result<(), String> {
    persist_tray(&rig, enabled)
}

fn persist_tray(rig: &Rig, enabled: bool) -> Result<(), String> {
    if enabled && !rig.tray_available() {
        return Err("Menu bar unavailable.".into());
    }
    let mut current = rig.config.lock().unwrap();
    let mut next = current.clone();
    next.tray = enabled;
    rig.store
        .lock()
        .unwrap()
        .save(&next)
        .map_err(|_| "Could not save menu bar settings.")?;
    *current = next;
    Ok(())
}

pub fn install(app: &tauri::AppHandle) -> Result<()> {
    let _ = HANDLE.set(app.clone());
    // SAFETY: setup runs on the main thread and the callback lives for the process.
    unsafe { mymfc_init_alerts(open_wallet) };
    let menu = MenuBuilder::new(app)
        .text("mac-show", "Show MyMFC")
        .text("mac-hide", "Hide MyMFC")
        .separator()
        .text("mac-logs", "Open mining logs")
        .text("mac-stop", "Stop mining")
        .text("mac-emergency", "Emergency stop")
        .separator()
        .text("mac-quit", "Quit MyMFC")
        .build()?;
    TrayIconBuilder::with_id("mymfc-menu")
        .icon(
            app.default_window_icon()
                .ok_or_else(|| anyhow::anyhow!("Missing menu bar icon"))?
                .clone(),
        )
        .tooltip("MyMFC")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "mac-show" => crate::show(app),
            "mac-hide" => {
                if let Some(window) = app.get_webview_window("main") {
                    app.state::<Arc<Rig>>()
                        .wallet_epoch
                        .fetch_add(1, Ordering::Relaxed);
                    let _ = window.hide();
                }
            }
            "mac-logs" => {
                app.state::<Arc<Rig>>()
                    .console_request
                    .fetch_add(1, Ordering::Relaxed);
                crate::show(app);
            }
            "mac-stop" => app.state::<Arc<Rig>>().halt(false),
            "mac-emergency" => app.state::<Arc<Rig>>().halt(true),
            "mac-quit" => crate::quit(app),
            _ => {}
        })
        .build(app)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Store;
    use std::{fs::File, path::Path};

    #[test]
    fn close_requires_both_user_preference_and_menu() {
        let rig = Rig::new(
            Default::default(),
            File::open("/dev/null").unwrap(),
            Store::open(Path::new(":memory:")).unwrap(),
        )
        .unwrap();
        assert!(persist_tray(&rig, true).is_err());
        rig.menu_ready.store(true, Ordering::Release);
        assert!(!rig.use_tray());
        persist_tray(&rig, true).unwrap();
        assert!(rig.use_tray());
        assert!(rig.store.lock().unwrap().config().unwrap().tray);
        rig.menu_ready.store(false, Ordering::Release);
        assert!(!rig.use_tray());
        persist_tray(&rig, false).unwrap();
        assert!(!rig.store.lock().unwrap().config().unwrap().tray);
    }

    #[test]
    fn unbundled_tests_cannot_prompt_or_deliver() {
        assert!(authorize().is_err());
        assert!(show("MyMFC", "Offline fixture").is_err());
    }
}
