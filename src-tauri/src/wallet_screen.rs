//! Screen capture policy for the main window while Wallet is mounted.
#[tauri::command]
pub fn protect_wallet_screen(window: tauri::WebviewWindow, enabled: bool) -> Result<(), String> {
    if window.label() != "main" {
        return Err("Unexpected wallet window.".into());
    }
    apply(&window, enabled)
}

#[cfg(windows)]
fn apply(window: &tauri::WebviewWindow, enabled: bool) -> Result<(), String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
    };
    let hwnd = window.hwnd().map_err(|_| "Window unavailable.")?;
    let mode = if enabled {
        WDA_EXCLUDEFROMCAPTURE
    } else {
        WDA_NONE
    };
    // Borrow the top-level HWND from the invoking Tauri window for this call only.
    if unsafe { SetWindowDisplayAffinity(hwnd.0 as _, mode) } == 0 {
        return Err("Windows capture protection unavailable.".into());
    }
    Ok(())
}

#[cfg(not(windows))]
fn apply(window: &tauri::WebviewWindow, enabled: bool) -> Result<(), String> {
    window
        .set_content_protected(enabled)
        .map_err(|_| "Capture protection unavailable.".into())
}
