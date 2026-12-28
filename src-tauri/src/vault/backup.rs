//! Single-account backups. No paths, encrypted records or entropy cross the WebView boundary.
use super::*;
use std::{
    ffi::OsString,
    fs::File,
    io::{Read, Seek, Write},
    os::windows::{ffi::OsStringExt, fs::OpenOptionsExt},
    path::PathBuf,
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::Controls::Dialogs::*;

const MAGIC: &[u8] = b"MyMFC:backup:mainnet:sr25519:v1\n";
const PREFIX: usize = MAGIC.len() + 16 + 24;
const MAX: usize = PREFIX + 48;
const BAD: &str = "Wrong backup password or damaged file.";
const BUSY_MSG: &str = "Another wallet operation is in progress.";
const EXPIRED: &str = "Backup expired. Choose the file again.";
const DUPLICATE: &str = "This account already exists. Nothing was replaced.";

pub(super) fn encode(entropy: &[u8], pass: &str) -> Result<Vec<u8>> {
    let salt = random::<16>()?;
    let nonce = random::<24>()?;
    let sealed = cipher(pass, &salt)?.encrypt(
        XNonce::from_slice(&nonce),
        Payload {
            msg: entropy,
            aad: MAGIC,
        },
    )?;
    Ok([MAGIC, &salt, &nonce, &sealed].concat())
}
fn validate(data: &[u8]) -> Result<()> {
    ensure!(
        data.starts_with(MAGIC)
            && matches!(data.len().checked_sub(PREFIX), Some(32 | 36 | 40 | 44 | 48)),
        "Unsupported backup"
    );
    Ok(())
}
pub(super) fn decode(data: &[u8], pass: &str) -> Result<Zeroizing<Vec<u8>>> {
    validate(data)?;
    let key = cipher(pass, &data[MAGIC.len()..PREFIX - 24])?;
    Ok(Zeroizing::new(key.decrypt(
        XNonce::from_slice(&data[PREFIX - 24..PREFIX]),
        Payload {
            msg: &data[PREFIX..],
            aad: MAGIC,
        },
    )?))
}
fn read_file(file: &mut File) -> Result<Vec<u8>> {
    ensure!(file.metadata()?.is_file(), "Not a file");
    let mut data = Vec::new();
    file.take(MAX as u64 + 1).read_to_end(&mut data)?;
    validate(&data)?;
    Ok(data)
}
fn save_file(path: &Path, data: &[u8], pass: &str, expected: &str) -> Result<()> {
    let mut file = File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .share_mode(0)
        .open(path)?;
    file.write_all(data)?;
    file.sync_all()?;
    file.rewind()?;
    let stored = read_file(&mut file)?;
    ensure!(
        stored == data && inspect(stored, pass)? == expected,
        "Readback failed"
    );
    Ok(())
}

fn owner(window: &tauri::WebviewWindow) -> Result<usize, String> {
    if window.label() != "main" || !window.is_focused().unwrap_or(false) {
        return Err("Focus the main window and try again.".into());
    }
    Ok(window.hwnd().map_err(|_| "Window unavailable.")?.0 as usize)
}
fn choose(owner: usize, save: bool) -> Result<Option<PathBuf>, String> {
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
        hwndOwner: owner as _,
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

fn prepare(db: &Connection, account: &str, password: &str, pass: &str) -> Result<Vec<u8>, String> {
    if pass == password {
        return Err("Choose a separate backup password.".into());
    }
    let row = record(db, account).map_err(|_| FAILED)?;
    match call(Request::Export(
        row,
        account.into(),
        Secret::new(password),
        Secret::new(pass),
    )) {
        Ok(Reply::Backup(bytes)) => Ok(bytes),
        _ => Err(FAILED.into()),
    }
}
fn inspect(data: Vec<u8>, password: &str) -> Result<String> {
    match call(Request::Inspect(data, Secret::new(password)))? {
        Reply::Address(a) => Ok(a),
        _ => anyhow::bail!("Invalid backup"),
    }
}

#[tauri::command]
pub async fn export_backup(
    window: tauri::WebviewWindow,
    rig: App<'_>,
    account: String,
    password: String,
    backup_password: String,
) -> Result<bool, String> {
    let password = Zeroizing::new(password);
    let pass = Zeroizing::new(backup_password);
    let handle = owner(&window)?;
    let root = rig.root.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = BUSY.try_lock().map_err(|_| BUSY_MSG)?;
        let data = {
            prepare(
                &open(&root).map_err(|_| STORAGE)?,
                &account,
                &password,
                &pass,
            )?
        };
        drop(password);
        let Some(path) = choose(handle, true)? else {
            return Ok(false);
        };
        save_file(&path, &data, &pass, &account).map_err(|e| {
            if e.downcast_ref::<std::io::Error>()
                .is_some_and(|x| x.kind() == std::io::ErrorKind::AlreadyExists)
            {
                "File already exists. Choose a new name."
            } else {
                "Backup could not be saved and verified. Do not use this file."
            }
        })?;
        Ok(true)
    })
    .await
    .map_err(|_| STORAGE)?
}

struct Selection {
    token: String,
    data: Vec<u8>,
    at: Instant,
}
static SELECTED: Mutex<Option<Selection>> = Mutex::new(None);
fn selected(token: &str, consume: bool) -> Result<Vec<u8>, String> {
    let mut slot = SELECTED.lock().map_err(|_| EXPIRED)?;
    let item = slot
        .as_ref()
        .filter(|s| s.token == token && s.at.elapsed() < Duration::from_secs(300))
        .ok_or(EXPIRED)?;
    let data = item.data.clone();
    if consume {
        *slot = None
    }
    Ok(data)
}
#[tauri::command]
pub fn forget_backup(token: String) {
    if let Ok(mut slot) = SELECTED.lock()
        && slot.as_ref().is_some_and(|s| s.token == token)
    {
        *slot = None
    }
}
#[tauri::command]
pub async fn choose_backup(window: tauri::WebviewWindow) -> Result<Option<String>, String> {
    let handle = owner(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = BUSY.try_lock().map_err(|_| BUSY_MSG)?;
        let Some(path) = choose(handle, false)? else {
            return Ok(None);
        };
        let data = File::open(path)
            .map_err(|_| "Could not open backup.")
            .and_then(|mut f| {
                read_file(&mut f).map_err(|_| "Damaged or unsupported MyMFC backup.")
            })?;
        let token = hex::encode(random::<24>().map_err(|_| STORAGE)?);
        *SELECTED.lock().map_err(|_| EXPIRED)? = Some(Selection {
            token: token.clone(),
            data,
            at: Instant::now(),
        });
        Ok(Some(token))
    })
    .await
    .map_err(|_| STORAGE)?
}
#[tauri::command]
pub async fn inspect_backup(token: String, password: String) -> Result<String, String> {
    let pass = Zeroizing::new(password);
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = BUSY.try_lock().map_err(|_| BUSY_MSG)?;
        let data = selected(&token, false)?;
        inspect(data, &pass).map_err(|_| BAD.into())
    })
    .await
    .map_err(|_| BAD)?
}
fn restore(
    db: &mut Connection,
    data: &[u8],
    backup: &str,
    expected: &str,
    local: &str,
) -> Result<(), String> {
    if backup == local {
        return Err("Choose a separate local password.".into());
    }
    let Reply::Sealed(sealed) = call(Request::Restore(
        data.to_vec(),
        expected.into(),
        Secret::new(backup),
        Secret::new(local),
    ))
    .map_err(|_| BAD)?
    else {
        return Err(BAD.into());
    };
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|_| STORAGE)?;
    if list(&tx)
        .map_err(|_| STORAGE)?
        .iter()
        .any(|a| a == expected)
    {
        return Err(DUPLICATE.into());
    }
    store_record(&tx, expected, sealed).map_err(|_| STORAGE)?;
    verify(&tx, expected, local).map_err(|_| STORAGE)?;
    tx.commit().map_err(|_| STORAGE.to_owned())
}
#[tauri::command]
pub async fn restore_backup(
    window: tauri::WebviewWindow,
    rig: App<'_>,
    token: String,
    expected: String,
    password: String,
    local_password: String,
) -> Result<(), String> {
    let pass = Zeroizing::new(password);
    let local = Zeroizing::new(local_password);
    owner(&window)?;
    let root = rig.root.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = BUSY.try_lock().map_err(|_| BUSY_MSG)?;
        let data = selected(&token, true)?;
        restore(
            &mut open(&root).map_err(|_| STORAGE)?,
            &data,
            &pass,
            &expected,
            &local,
        )
    })
    .await
    .map_err(|_| STORAGE)?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn backup_rejects_malformed_files() {
        for n in 0..=MAX + 1 {
            assert!(validate(&vec![0; n]).is_err())
        }
        for n in [16, 20, 24, 28, 32] {
            let mut bytes = MAGIC.to_vec();
            bytes.resize(PREFIX + n + 16, 0);
            validate(&bytes).unwrap();
            bytes[0] ^= 1;
            assert!(validate(&bytes).is_err());
        }
    }
    #[test]
    fn selection_is_scoped_and_single_use() {
        *SELECTED.lock().unwrap() = Some(Selection {
            token: "once".into(),
            data: vec![1],
            at: Instant::now(),
        });
        forget_backup("other".into());
        assert!(selected("other", true).is_err());
        assert!(selected("once", false).is_ok());
        assert!(selected("once", true).is_ok());
        assert!(selected("once", false).is_err());
        *SELECTED.lock().unwrap() = Some(Selection {
            token: "old".into(),
            data: vec![],
            at: Instant::now() - Duration::from_secs(301),
        });
        assert!(selected("old", false).is_err());
        forget_backup("old".into());
    }
    #[test]
    fn encrypted_file_restores_only_the_expected_account() {
        let dir = std::env::temp_dir().join(format!(
            "mymfc-backup-{}",
            hex::encode(random::<12>().unwrap())
        ));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("wallet.mymfc");
        let entropy = [42u8; 32];
        let addr = address(&entropy).unwrap();
        let pass = "independent backup fixture";
        let local = "independent local fixture";
        let source = dir.join("source");
        std::fs::create_dir(&source).unwrap();
        let bytes = {
            let db = open(&source).unwrap();
            let original = "original wallet fixture";
            insert(&db, &entropy, &addr, original).unwrap();
            assert!(prepare(&db, &addr, original, original).is_err());
            assert!(prepare(&db, &addr, "incorrect fixture", pass).is_err());
            prepare(&db, &addr, original, pass).unwrap()
        };
        std::fs::remove_file(source.join("wallet-v1.sqlite")).unwrap();
        std::fs::remove_dir(source).unwrap();
        assert!(!bytes.windows(entropy.len()).any(|w| w == entropy));
        assert_ne!(bytes, encode(&entropy, pass).unwrap());
        save_file(&path, &bytes, pass, &addr).unwrap();
        assert!(save_file(&path, b"never replace", pass, &addr).is_err());
        let saved = read_file(&mut File::open(&path).unwrap()).unwrap();
        assert_eq!(saved, bytes);
        assert!(decode(&bytes, "wrong password fixture").is_err());
        for index in [MAGIC.len(), PREFIX - 1, MAX - 1] {
            let mut invalid = bytes.clone();
            invalid[index] ^= 1;
            assert!(decode(&invalid, pass).is_err());
        }
        {
            let mut db = open(&dir).unwrap();
            assert!(restore(&mut db, &bytes, pass, "other", local).is_err());
            assert!(restore(&mut db, &bytes, pass, &addr, pass).is_err());
            assert!(list(&db).unwrap().is_empty());
            db.execute_batch("CREATE TEMP TRIGGER damage AFTER INSERT ON accounts BEGIN UPDATE accounts SET sealed=zeroblob(32) WHERE address=NEW.address; END;").unwrap();
            assert!(restore(&mut db, &saved, pass, &addr, local).is_err());
            assert!(list(&db).unwrap().is_empty());
            db.execute_batch("DROP TRIGGER damage").unwrap();
            restore(&mut db, &saved, pass, &addr, local).unwrap();
            assert_eq!(
                restore(&mut db, &bytes, pass, &addr, "other password fixture").unwrap_err(),
                DUPLICATE
            );
        }
        {
            let db = open(&dir).unwrap();
            assert_eq!(list(&db).unwrap(), std::slice::from_ref(&addr));
            verify(&db, &addr, local).unwrap();
            assert!(verify(&db, &addr, pass).is_err());
        }
        std::fs::remove_file(path).unwrap();
        std::fs::remove_file(dir.join("wallet-v1.sqlite")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
