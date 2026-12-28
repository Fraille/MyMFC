use anyhow::{Context, Result, ensure};
use windows::{
    Data::Xml::Dom::XmlDocument,
    UI::Notifications::{NotificationSetting, ToastNotification, ToastNotificationManager},
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    core::HSTRING,
};
use windows_sys::Win32::System::Registry::*;

const ID: &str = "com.fraille.mymfc";
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}

// Register the unpackaged desktop identity for this user on first delivery.
fn register() -> Result<()> {
    let key = wide(&format!(r"Software\Classes\AppUserModelId\{ID}"));
    let name = wide("MyMFC");
    let mut handle = std::ptr::null_mut();
    // SAFETY: all strings are terminated, handle is closed on every successful open.
    unsafe {
        ensure!(
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                0,
                std::ptr::null(),
                0,
                KEY_SET_VALUE,
                std::ptr::null(),
                &mut handle,
                std::ptr::null_mut()
            ) == 0,
            "Cannot register notifications"
        );
        let result = RegSetValueExW(
            handle,
            wide("DisplayName").as_ptr(),
            0,
            REG_SZ,
            name.as_ptr().cast(),
            (name.len() * 2) as u32,
        );
        RegCloseKey(handle);
        ensure!(result == 0, "Cannot set notification name");
    }
    Ok(())
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn deliver(title: &str, body: &str) -> Result<()> {
    register()?;
    let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(ID))
        .context("Create notifier")?;
    // A newly registered app can have no per-user setting until its first toast.
    // Show still enforces Windows notification policy.
    match notifier.Setting() {
        Ok(value) => ensure!(
            value == NotificationSetting::Enabled,
            "Windows notifications disabled"
        ),
        Err(e) if e.code().0 as u32 == 0x80070490 => {}
        Err(e) => return Err(e).context("Read notification settings"),
    }
    let xml = XmlDocument::new()?;
    xml.LoadXml(&HSTRING::from(format!(r#"<toast><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual></toast>"#,escape(title),escape(body))))?;
    notifier
        .Show(&ToastNotification::CreateToastNotification(&xml)?)
        .context("Show Windows toast")?;
    Ok(())
}
pub(crate) fn show(title: &str, body: &str) -> Result<()> {
    // SAFETY: dedicated worker thread, balanced initialization after all COM objects drop.
    unsafe {
        RoInitialize(RO_INIT_MULTITHREADED)?;
    }
    let result = deliver(title, body);
    unsafe {
        RoUninitialize();
    }
    result
}

pub const HELP: &str = "Check Windows Settings > System > Notifications for MyMFC.";
