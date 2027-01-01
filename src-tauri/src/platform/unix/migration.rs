//! Run before Tauri creates a WebView or opens either SQLite database.
//! Rename whole directories on the same volume, preserving WALs and permissions.
use anyhow::{Context, Result, ensure};
use std::{
    ffi::CString,
    fs::{self, File},
    io::ErrorKind,
    os::unix::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt},
    },
    path::Path,
};

const OLD: &str = "com.fraille.mymfc.preview";
const NEW: &str = "com.fraille.mymfc";

fn directory(path: &Path) -> Result<bool> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
        Ok(m) => {
            // SAFETY: geteuid has no preconditions.
            ensure!(
                m.is_dir() && m.uid() == unsafe { libc::geteuid() } && m.mode() & 0o022 == 0,
                "Unsafe profile directory"
            );
            Ok(true)
        }
    }
}

fn exclusive(from: &Path, to: &Path) -> Result<()> {
    let from = CString::new(from.as_os_str().as_bytes())?;
    let to = CString::new(to.as_os_str().as_bytes())?;
    // SAFETY: both names are live NUL-terminated strings. Never replace a target.
    if unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

fn migrate(library: &Path) -> Result<()> {
    let support = library.join("Application Support");
    let web = library.join("WebKit");
    let old = support.join(OLD);
    let new = support.join(NEW);
    if !directory(library)? || !directory(&support)? || !directory(&old)? {
        return Ok(());
    }
    ensure!(!directory(&new)?, "Both profiles exist");
    let lock = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(old.join("instance.lock"))?;
    let meta = lock.metadata()?;
    // SAFETY: geteuid has no preconditions.
    ensure!(
        meta.is_file() && meta.nlink() == 1 && meta.uid() == unsafe { libc::geteuid() },
        "Unsafe profile lock"
    );
    lock.try_lock().context("Quit the preview first")?;
    super::prepare_profile(&old)?;
    super::prepare_databases(&old)?;

    let old_web = web.join(OLD);
    let new_web = web.join(NEW);
    let move_web = directory(&web)? && directory(&old_web)?;
    // A marker inside the locked profile distinguishes an interrupted rename
    // from an unrelated existing WebKit store. The app directory commits last.
    let marker = old.join(".webkit-migration-v1");
    if move_web {
        ensure!(!directory(&new_web)?, "Both WebKit stores exist");
        let id = old_web.symlink_metadata()?.ino().to_string();
        if !marker.try_exists()? {
            let mut temp = tempfile::NamedTempFile::new_in(&old)?;
            std::io::Write::write_all(&mut temp, id.as_bytes())?;
            temp.as_file().sync_all()?;
            temp.persist_noclobber(&marker)?;
        }
        verify_marker(&marker, &old_web)?;
        exclusive(&old_web, &new_web)?;
    } else if directory(&new_web)? || marker.try_exists()? {
        verify_marker(&marker, &new_web)?;
    }
    if let Err(err) = exclusive(&old, &new) {
        if move_web {
            exclusive(&new_web, &old_web)?;
        }
        return Err(err);
    }
    Ok(())
}

fn verify_marker(marker: &Path, target: &Path) -> Result<()> {
    let m = marker.symlink_metadata()?;
    ensure!(
        m.is_file() && m.nlink() == 1 && m.len() <= 20 && directory(target)?,
        "Invalid migration state"
    );
    ensure!(
        fs::read_to_string(marker)? == target.symlink_metadata()?.ino().to_string(),
        "Different WebKit store"
    );
    Ok(())
}

pub fn before_start() -> bool {
    if cfg!(debug_assertions) {
        return true;
    }
    let result = std::env::home_dir()
        .context("Missing home")
        .and_then(|home| migrate(&home.join("Library")));
    if result.is_err() {
        let _ = std::process::Command::new("/usr/bin/osascript")
            .args(["-e", r#"display alert "MyMFC could not migrate your profile" message "Quit all copies of MyMFC and try again. If both profiles exist, keep both and contact support. Do not delete wallet files." as critical"#]).status();
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn fixture() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let profile = dir.path().join("Application Support").join(OLD);
        let web = dir.path().join("WebKit").join(OLD);
        super::super::prepare_profile(&profile).unwrap();
        super::super::prepare_profile(&web).unwrap();
        (dir, profile, web)
    }
    #[test]
    fn preserves_sqlite_rows_and_never_replaces_existing_data() {
        let (dir, profile, _) = fixture();
        let target = profile.with_file_name(NEW);
        for file in ["wallet-v1.sqlite", "history.sqlite"] {
            let db = rusqlite::Connection::open(profile.join(file)).unwrap();
            db.execute_batch(
                "CREATE TABLE fixture(value TEXT); INSERT INTO fixture VALUES ('sentinel');",
            )
            .unwrap();
        }
        migrate(dir.path()).unwrap();
        for file in ["wallet-v1.sqlite", "history.sqlite"] {
            let db = rusqlite::Connection::open_with_flags(
                target.join(file),
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )
            .unwrap();
            let result: String = db
                .query_row("SELECT value FROM fixture", [], |row| row.get(0))
                .unwrap();
            assert_eq!(result, "sentinel");
        }
    }
    #[test]
    fn moves_whole_profile_once() {
        let (dir, profile, web) = fixture();
        for name in ["history.sqlite", "wallet-v1.sqlite", "wallet-v1.sqlite-wal"] {
            fs::write(profile.join(name), name).unwrap();
        }
        fs::write(web.join("settings"), "Preview").unwrap();
        migrate(dir.path()).unwrap();
        migrate(dir.path()).unwrap();
        for name in ["history.sqlite", "wallet-v1.sqlite", "wallet-v1.sqlite-wal"] {
            assert_eq!(
                fs::read_to_string(profile.with_file_name(NEW).join(name)).unwrap(),
                name
            );
        }
        assert_eq!(
            fs::read_to_string(web.with_file_name(NEW).join("settings")).unwrap(),
            "Preview"
        );
    }
    #[test]
    fn rejects_live_profile_collisions_and_links() {
        let (dir, profile, web) = fixture();
        let lock = File::create(profile.join("instance.lock")).unwrap();
        lock.try_lock().unwrap();
        assert!(migrate(dir.path()).is_err());
        drop(lock);
        let target = profile.with_file_name(NEW);
        fs::create_dir(&target).unwrap();
        assert!(migrate(dir.path()).is_err());
        fs::remove_dir(target).unwrap();
        fs::create_dir(web.with_file_name(NEW)).unwrap();
        assert!(migrate(dir.path()).is_err());
        fs::remove_dir(web.with_file_name(NEW)).unwrap();
        symlink("missing", profile.join("wallet-v1.sqlite")).unwrap();
        assert!(migrate(dir.path()).is_err());
        assert!(web.is_dir() && profile.is_dir());
    }
    #[test]
    fn resumes_only_our_interrupted_webkit_move() {
        let (dir, profile, web) = fixture();
        let id = web.metadata().unwrap().ino().to_string();
        exclusive(&web, &web.with_file_name(NEW)).unwrap();
        assert!(migrate(dir.path()).is_err());
        fs::write(profile.join(".webkit-migration-v1"), id).unwrap();
        migrate(dir.path()).unwrap();
        assert!(profile.with_file_name(NEW).is_dir());
    }
}
