//! Parent native dialogs to the invoking window. Never pass HWND or file paths to JS.
use std::{
    ffi::OsString,
    fs::File,
    os::windows::{ffi::OsStringExt, fs::OpenOptionsExt},
    path::{Path, PathBuf},
};
use windows_sys::Win32::UI::Controls::Dialogs::*;

pub struct DialogOwner(usize);
pub fn dialog_owner(window: &tauri::WebviewWindow) -> Result<DialogOwner, String> {
    Ok(DialogOwner(
        window.hwnd().map_err(|_| "Window unavailable.")?.0 as usize,
    ))
}

pub fn create_backup(path: &Path) -> std::io::Result<File> {
    File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .share_mode(0)
        .open(path)
}
pub fn choose_backup_path(owner: DialogOwner, save: bool) -> Result<Option<PathBuf>, String> {
    let mut buffer = vec![0u16; 32768];
    let filter: Vec<_> = "MyMFC encrypted wallet (*.mymfc)\0*.mymfc\0\0"
        .encode_utf16()
        .collect();
    let ext: Vec<_> = "mymfc\0".encode_utf16().collect();
    let title: Vec<_> = if save {
        "Save encrypted wallet backup\0"
    } else {
        "Open encrypted wallet backup\0"
    }
    .encode_utf16()
    .collect();
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner.0 as _,
        lpstrFilter: filter.as_ptr(),
        nFilterIndex: 1,
        lpstrFile: buffer.as_mut_ptr(),
        nMaxFile: buffer.len() as u32,
        lpstrDefExt: ext.as_ptr(),
        lpstrTitle: title.as_ptr(),
        Flags: OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | OFN_DONTADDTORECENT
            | OFN_HIDEREADONLY
            | OFN_NODEREFERENCELINKS
            | if save {
                OFN_NOTESTFILECREATE
            } else {
                OFN_FILEMUSTEXIST
            },
        ..Default::default()
    };
    // The owned synchronous dialog borrows the live UTF-16 buffers for this call only.
    let ok = unsafe {
        if save {
            GetSaveFileNameW(&mut dialog)
        } else {
            GetOpenFileNameW(&mut dialog)
        }
    };
    if ok == 0 {
        return if unsafe { CommDlgExtendedError() } == 0 {
            Ok(None)
        } else {
            Err("File dialog unavailable.".into())
        };
    }
    let end = buffer.iter().position(|x| *x == 0).ok_or("Invalid path.")?;
    let path = PathBuf::from(OsString::from_wide(&buffer[..end]));
    if !path.is_absolute()
        || !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case(std::ffi::OsStr::new("mymfc")))
    {
        return Err("Choose a .mymfc file.".into());
    }
    Ok(Some(path))
}

pub fn confirm_payment(owner: DialogOwner, text: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_YESNO, MessageBoxW,
    };
    let body = text.encode_utf16().chain([0]).collect::<Vec<_>>();
    let title = "MyMFC · Confirm Mainnet payment"
        .encode_utf16()
        .chain([0])
        .collect::<Vec<_>>();
    // Owned native prompt independent of the WebView. Close, failure or Enter defaults to No.
    unsafe {
        MessageBoxW(
            owner.0 as _,
            body.as_ptr(),
            title.as_ptr(),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
        ) == IDYES
    }
}
pub fn protect_screen(window: &tauri::WebviewWindow, enabled: bool) -> Result<(), String> {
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
