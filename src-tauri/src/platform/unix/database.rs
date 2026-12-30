//! Database files can contain encrypted keys, addresses and payment history.
//! Only open additional file descriptors during startup, before SQLite has POSIX locks.
use anyhow::{Result, ensure};
use rusqlite::{Connection, OpenFlags};
use std::{
    fs::{self, File, Metadata, Permissions},
    io::ErrorKind,
    os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    path::Path,
};

fn owned_file(meta: &Metadata) -> Result<()> {
    // SAFETY: geteuid has no preconditions.
    ensure!(
        meta.is_file() && meta.nlink() == 1 && meta.uid() == unsafe { libc::geteuid() },
        "Expected a regular, private database file owned by this user"
    );
    Ok(())
}

fn inspect(path: &Path, startup: bool) -> Result<()> {
    for suffix in ["", "-journal", "-wal", "-shm"] {
        let mut name = path.as_os_str().to_owned();
        name.push(suffix);
        let meta = match fs::symlink_metadata(&name) {
            Ok(m) => m,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => return Err(e.into()),
        };
        owned_file(&meta)?;
        if meta.mode() & 0o077 != 0 {
            ensure!(startup, "Unsafe database permissions. Restart MyMFC.");
            let file = File::options()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(&name)?;
            let actual = file.metadata()?;
            owned_file(&actual)?;
            ensure!(
                actual.dev() == meta.dev() && actual.ino() == meta.ino(),
                "Database changed during startup"
            );
            file.set_permissions(Permissions::from_mode(0o600))?;
        }
    }
    Ok(())
}

pub(crate) fn prepare_databases(root: &Path) -> Result<()> {
    for name in ["wallet-v1.sqlite", "history.sqlite"] {
        inspect(&root.join(name), true)?;
    }
    Ok(())
}

pub(crate) fn database(path: &Path, read_only: bool) -> Result<Connection> {
    if path == Path::new(":memory:") {
        return Ok(Connection::open_in_memory()?);
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    ensure!(
        parent.symlink_metadata()?.is_dir(),
        "Invalid database directory"
    );
    let path = parent.canonicalize()?.join(
        path.file_name()
            .ok_or_else(|| anyhow::anyhow!("Missing database name"))?,
    );
    inspect(&path, false)?;
    if !read_only {
        // Exclusive creation also protects callers running without the application umask.
        match File::options()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(_) => (),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => (),
            Err(e) => return Err(e.into()),
        }
    }
    let access = if read_only {
        OpenFlags::SQLITE_OPEN_READ_ONLY
    } else {
        OpenFlags::SQLITE_OPEN_READ_WRITE
    };
    Ok(Connection::open_with_flags(
        &path,
        access | OpenFlags::SQLITE_OPEN_NOFOLLOW | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn restrict_legacy_files_and_reject_links_without_changing_targets() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let outside = root.join("unrelated");
        fs::write(&outside, b"unchanged").unwrap();
        fs::set_permissions(&outside, Permissions::from_mode(0o644)).unwrap();
        for name in [
            "wallet-v1.sqlite",
            "history.sqlite",
            "wallet-v1.sqlite-wal",
            "wallet-v1.sqlite-shm",
            "wallet-v1.sqlite-journal",
        ] {
            let path = root.join(name);
            fs::write(&path, b"existing").unwrap();
            fs::set_permissions(&path, Permissions::from_mode(0o644)).unwrap();
            prepare_databases(root).unwrap();
            assert_eq!(path.metadata().unwrap().mode() & 0o777, 0o600);
            assert_eq!(fs::read(&path).unwrap(), b"existing");
            fs::remove_file(&path).unwrap();
            for hard in [false, true] {
                if hard {
                    fs::hard_link(&outside, &path).unwrap();
                } else {
                    symlink(&outside, &path).unwrap();
                }
                assert!(prepare_databases(root).is_err());
                assert!(
                    database(
                        &root.join(if name.starts_with("history") {
                            "history.sqlite"
                        } else {
                            "wallet-v1.sqlite"
                        }),
                        false
                    )
                    .is_err()
                );
                fs::remove_file(&path).unwrap();
            }
        }
        assert_eq!(outside.metadata().unwrap().mode() & 0o777, 0o644);
        assert_eq!(fs::read(outside).unwrap(), b"unchanged");
    }

    #[test]
    fn private_creation_and_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wallet-v1.sqlite");
        assert!(database(&path, true).is_err());
        let db = database(&path, false).unwrap();
        db.execute_batch("CREATE TABLE fixture(v INTEGER)").unwrap();
        assert_eq!(path.metadata().unwrap().mode() & 0o777, 0o600);
        let reader = database(&path, true).unwrap();
        assert!(reader.execute_batch("DROP TABLE fixture").is_err());
        fs::set_permissions(&path, Permissions::from_mode(0o644)).unwrap();
        assert!(database(&path, false).is_err());
    }
}
