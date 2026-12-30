//! Single-account backups. No paths, encrypted records or entropy cross the WebView boundary.
use super::*;
use std::{
    fs::File,
    io::{Read, Seek, Write},
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

const BACKUP_MIN: usize = 12;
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
    let sealed = cipher(pass, &salt, BACKUP_MIN)?.encrypt(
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
    let key = cipher(pass, &data[MAGIC.len()..PREFIX - 24], BACKUP_MIN)?;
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
    let mut file = crate::platform::create_backup(path)?;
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

fn owner(window: &tauri::WebviewWindow) -> Result<crate::platform::DialogOwner, String> {
    if window.label() != "main" || !window.is_focused().unwrap_or(false) {
        return Err("Focus the main window and try again.".into());
    }
    crate::platform::dialog_owner(window)
}

fn session(state: &crate::Rig) -> Result<u32, String> {
    if state.exiting.load(Ordering::Acquire) {
        return Err(EXPIRED.into());
    }
    Ok(state.wallet_epoch.load(Ordering::Acquire))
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
    let state = rig.inner().clone();
    let epoch = session(&state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = BUSY.try_lock().map_err(|_| BUSY_MSG)?;
        let data = {
            prepare(
                &open(&state.root).map_err(|_| STORAGE)?,
                &account,
                &password,
                &pass,
            )?
        };
        drop(password);
        if session(&state)? != epoch {
            return Err(EXPIRED.into());
        }
        let Some(path) = crate::platform::choose_backup_path(handle, true)? else {
            return Ok(false);
        };
        if session(&state)? != epoch {
            return Err(EXPIRED.into());
        }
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
    epoch: u32,
    // A restore takes the bytes once. Keep the token revocable until commit.
    data: Option<Vec<u8>>,
    at: Instant,
}
impl Selection {
    fn matches(&self, token: &str, epoch: u32) -> bool {
        self.token == token && self.epoch == epoch && self.at.elapsed() < Duration::from_secs(300)
    }
}
static SELECTED: Mutex<Option<Selection>> = Mutex::new(None);
fn selected(token: &str, epoch: u32, consume: bool) -> Result<Vec<u8>, String> {
    let mut slot = SELECTED.lock().map_err(|_| EXPIRED)?;
    let item = slot
        .as_mut()
        .filter(|s| s.matches(token, epoch))
        .ok_or(EXPIRED)?;
    if consume {
        item.data.take()
    } else {
        item.data.clone()
    }
    .ok_or_else(|| EXPIRED.into())
}
fn current(token: &str, epoch: u32) -> bool {
    SELECTED
        .lock()
        .is_ok_and(|slot| slot.as_ref().is_some_and(|s| s.matches(token, epoch)))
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
pub async fn choose_backup(
    window: tauri::WebviewWindow,
    rig: App<'_>,
) -> Result<Option<String>, String> {
    let state = rig.inner().clone();
    let epoch = session(&state)?;
    let handle = owner(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = BUSY.try_lock().map_err(|_| BUSY_MSG)?;
        *SELECTED.lock().map_err(|_| EXPIRED)? = None;
        let Some(path) = crate::platform::choose_backup_path(handle, false)? else {
            return Ok(None);
        };
        let mut options = File::options();
        options.read(true);
        #[cfg(unix)]
        crate::platform::restrict_backup_read(&mut options);
        let data = options
            .open(path)
            .map_err(|_| "Could not open backup.")
            .and_then(|mut f| {
                read_file(&mut f).map_err(|_| "Damaged or unsupported MyMFC backup.")
            })?;
        if session(&state)? != epoch {
            return Err(EXPIRED.into());
        }
        let token = hex::encode(random::<24>().map_err(|_| STORAGE)?);
        *SELECTED.lock().map_err(|_| EXPIRED)? = Some(Selection {
            token: token.clone(),
            data: Some(data),
            epoch,
            at: Instant::now(),
        });
        Ok(Some(token))
    })
    .await
    .map_err(|_| STORAGE)?
}
#[tauri::command]
pub async fn inspect_backup(
    window: tauri::WebviewWindow,
    rig: App<'_>,
    token: String,
    password: String,
) -> Result<String, String> {
    let pass = Zeroizing::new(password);
    owner(&window)?;
    let state = rig.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = BUSY.try_lock().map_err(|_| BUSY_MSG)?;
        let data = selected(&token, session(&state)?, false)?;
        let address = inspect(data, &pass).map_err(|_| BAD)?;
        if !current(&token, session(&state)?) {
            return Err(EXPIRED.into());
        }
        Ok(address)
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
    authorized: impl Fn() -> bool,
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
    if !authorized() {
        return Err(EXPIRED.into());
    }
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
    let state = rig.inner().clone();
    let epoch = session(&state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = BUSY.try_lock().map_err(|_| BUSY_MSG)?;
        let data = selected(&token, epoch, true)?;
        let result = restore(
            &mut open(&state.root).map_err(|_| STORAGE)?,
            &data,
            &pass,
            &expected,
            &local,
            || session(&state).is_ok_and(|now| now == epoch && current(&token, now)),
        );
        forget_backup(token);
        result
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
    #[cfg(unix)]
    #[test]
    fn backup_files_are_private_and_links_are_refused() {
        use std::os::unix::fs::{MetadataExt, symlink};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("offline.mymfc");
        let file = crate::platform::create_backup(&path).unwrap();
        assert_eq!(file.metadata().unwrap().mode() & 0o077, 0);
        let link = dir.path().join("link.mymfc");
        symlink(&path, &link).unwrap();
        assert!(crate::platform::create_backup(&link).is_err());
        let mut options = File::options();
        options.read(true);
        crate::platform::restrict_backup_read(&mut options);
        assert!(options.open(link).is_err());
        let mut folder = options.open(dir.path()).unwrap();
        assert!(read_file(&mut folder).is_err());
    }

    #[test]
    fn selection_is_scoped_and_single_use() {
        *SELECTED.lock().unwrap() = Some(Selection {
            token: "once".into(),
            data: Some(vec![1]),
            epoch: 2,
            at: Instant::now(),
        });
        forget_backup("other".into());
        assert!(selected("other", 2, true).is_err());
        assert!(selected("once", 3, false).is_err());
        assert!(selected("once", 3, true).is_err());
        assert!(selected("once", 2, false).is_ok());
        assert!(selected("once", 2, true).is_ok());
        assert!(selected("once", 2, false).is_err());
        assert!(current("once", 2));
        assert!(!current("once", 3));
        forget_backup("once".into());
        assert!(!current("once", 2));
        *SELECTED.lock().unwrap() = Some(Selection {
            token: "old".into(),
            data: Some(vec![]),
            epoch: 2,
            at: Instant::now() - Duration::from_secs(301),
        });
        assert!(selected("old", 2, false).is_err());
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
        let local = "local-08";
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
            assert!(restore(&mut db, &bytes, pass, "other", local, || true).is_err());
            assert!(restore(&mut db, &bytes, pass, &addr, pass, || true).is_err());
            assert!(list(&db).unwrap().is_empty());
            db.execute_batch("CREATE TEMP TRIGGER damage AFTER INSERT ON accounts BEGIN UPDATE accounts SET sealed=zeroblob(32) WHERE address=NEW.address; END;").unwrap();
            assert!(restore(&mut db, &saved, pass, &addr, local, || true).is_err());
            assert!(list(&db).unwrap().is_empty());
            db.execute_batch("DROP TRIGGER damage").unwrap();
            assert_eq!(
                restore(&mut db, &saved, pass, &addr, local, || false).unwrap_err(),
                EXPIRED
            );
            assert!(list(&db).unwrap().is_empty());
            restore(&mut db, &saved, pass, &addr, local, || true).unwrap();
            assert_eq!(
                restore(
                    &mut db,
                    &bytes,
                    pass,
                    &addr,
                    "other password fixture",
                    || true
                )
                .unwrap_err(),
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
