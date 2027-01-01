//! Screen capture policy for the main window while Wallet is mounted.
#[tauri::command]
pub fn protect_wallet_screen(window: tauri::WebviewWindow, enabled: bool) -> Result<(), String> {
    if window.label() != "main" {
        return Err("Unexpected wallet window.".into());
    }
    crate::platform::protect_screen(&window, enabled)
}
