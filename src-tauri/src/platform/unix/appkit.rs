//! AppKit objects never leave the main thread. IPC receives neither paths nor native handles.
use objc2_app_kit::{
    NSAlert, NSAlertSecondButtonReturn, NSModalResponseOK, NSOpenPanel, NSSavePanel,
};
use objc2_foundation::{MainThreadMarker, NSArray, NSString};
use std::{
    path::PathBuf,
    sync::{Mutex, mpsc},
};
use tauri::WebviewWindow;

pub struct DialogOwner(WebviewWindow);

pub fn dialog_owner(window: &WebviewWindow) -> Result<DialogOwner, String> {
    if window.label() != "main" || !window.is_focused().unwrap_or(false) {
        return Err("Focus MyMFC and try again.".into());
    }
    Ok(DialogOwner(window.clone()))
}

// Called only by blocking workers. Prevent reentrant dialogs during the modal event loop.
fn prompt<T: Send + 'static>(
    owner: DialogOwner,
    show: impl FnOnce(MainThreadMarker) -> T + Send + 'static,
) -> Result<T, String> {
    static BUSY: Mutex<()> = Mutex::new(());
    let _guard = BUSY
        .try_lock()
        .map_err(|_| "Close the current dialog first.")?;
    let (tx, rx) = mpsc::channel();
    let window = owner.0;
    window
        .clone()
        .run_on_main_thread(move || {
            if let Some(mtm) = MainThreadMarker::new()
                && window.is_visible().unwrap_or(false)
                && window.is_focused().unwrap_or(false)
                && !window.is_minimized().unwrap_or(true)
            {
                let _ = tx.send(show(mtm));
            }
        })
        .map_err(|_| "Dialog unavailable.")?;
    rx.recv()
        .map_err(|_| "Return to MyMFC and try again.".into())
}

fn approved(response: isize) -> bool {
    response == NSAlertSecondButtonReturn
}

pub fn confirm_payment(owner: DialogOwner, text: &str) -> bool {
    confirm(owner, text, "MyMFC · Confirm Mainnet payment", "Send MFC")
}

pub fn confirm_update(owner: DialogOwner, text: &str) -> bool {
    confirm(
        owner,
        text,
        "MyMFC · Install verified update",
        "Install and restart",
    )
}

fn confirm(owner: DialogOwner, text: &str, title: &'static str, action: &'static str) -> bool {
    let text = text.to_owned();
    prompt(owner, move |mtm| {
        let alert = NSAlert::new(mtm);
        alert.setMessageText(&NSString::from_str(title));
        alert.setInformativeText(&NSString::from_str(&text));
        // The first button is the default. Return must always cancel.
        alert
            .addButtonWithTitle(&NSString::from_str("Cancel"))
            .setKeyEquivalent(&NSString::from_str("\r"));
        alert
            .addButtonWithTitle(&NSString::from_str(action))
            .setKeyEquivalent(&NSString::from_str(""));
        approved(alert.runModal())
    })
    .unwrap_or(false)
}

fn checked_path(path: PathBuf) -> Result<Option<PathBuf>, String> {
    if !path.is_absolute() || path.extension() != Some(std::ffi::OsStr::new("mymfc")) {
        return Err("Choose a local .mymfc file.".into());
    }
    Ok(Some(path))
}

pub fn choose_backup_path(owner: DialogOwner, save: bool) -> Result<Option<PathBuf>, String> {
    prompt(owner, move |mtm| {
        let panel = if save {
            let panel = NSSavePanel::savePanel(mtm);
            panel.setTitle(Some(&NSString::from_str("Save encrypted wallet backup")));
            panel.setNameFieldStringValue(&NSString::from_str("wallet.mymfc"));
            panel
        } else {
            let panel = NSOpenPanel::openPanel(mtm);
            panel.setTitle(Some(&NSString::from_str("Open encrypted wallet backup")));
            panel.setResolvesAliases(false);
            panel.setAllowsMultipleSelection(false);
            panel.setCanChooseDirectories(false);
            panel.into_super()
        };
        // The portable backup format has no registered system content type.
        #[allow(deprecated)]
        panel.setAllowedFileTypes(Some(&NSArray::from_retained_slice(&[NSString::from_str(
            "mymfc",
        )])));
        if panel.runModal() != NSModalResponseOK {
            return Ok(None);
        }
        let path = panel
            .URL()
            .filter(|url| url.isFileURL())
            .and_then(|url| url.to_file_path())
            .ok_or("Choose a local .mymfc file.")?;
        checked_path(path)
    })?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicit_send_approves() {
        for code in [-1001, -1000, 0, 1, 1000, 1002] {
            assert!(!approved(code));
        }
        assert!(approved(1001));
    }
    #[test]
    fn only_absolute_backup_paths() {
        assert!(checked_path("wallet.mymfc".into()).is_err());
        assert!(checked_path("/tmp/wallet.txt".into()).is_err());
        assert!(checked_path("/tmp/wallet.mymfc".into()).unwrap().is_some());
    }
}
