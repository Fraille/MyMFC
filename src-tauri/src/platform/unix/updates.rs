//! Do not discover, download or run Windows release assets on Unix.
use crate::App;
const UNAVAILABLE: &str = "Signed updates are unavailable on this platform.";

#[tauri::command]
pub async fn check_updates(
    rig: App<'_>,
    preview: bool,
    notify: bool,
) -> Result<Option<String>, String> {
    let _ = (rig, preview, notify);
    Err(UNAVAILABLE.into())
}
#[tauri::command]
pub async fn download_update(app: tauri::AppHandle, tag: String) -> Result<(u64, String), String> {
    let _ = (app, tag);
    Err(UNAVAILABLE.into())
}
#[tauri::command]
pub async fn install_update(
    window: tauri::WebviewWindow,
    rig: App<'_>,
    tag: String,
) -> Result<(), String> {
    let _ = (window, rig, tag);
    Err(UNAVAILABLE.into())
}
