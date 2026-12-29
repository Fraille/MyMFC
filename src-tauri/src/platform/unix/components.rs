//! Shared Unix file checks. Linux packages require root ownership.
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::Read,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};

#[cfg(any(target_os = "linux", test))]
pub const COMPONENT_DIR: &str = "/usr/lib/mymfc/mining/1.10.2";
pub const NODE: &str = "mfc-node";
#[cfg(any(target_os = "linux", test))]
pub const CUDA: &str = "MFCCudaMiner";
#[cfg(any(target_os = "linux", test))]
const PINS: [(&str, &str); 3] = [
    (
        NODE,
        "4881272b432799789d08ea931d8f130fcebfb114e25d627109d1d0d65d0985b8",
    ),
    (
        CUDA,
        "5319c10cdc617c75064be8cd64e6b6100788aaab3937100af8cd432277c43225",
    ),
    (
        "chain-spec.raw.json",
        "2c74a788aabd72f069a0fa6157a0b9ff0154c48cd2e132972d827106ca706dda",
    ),
];

fn check(mut file: File, expected: &str) -> Result<File> {
    let mut hash = Sha256::new();
    let mut buf = [0; 65536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    ensure!(
        hex::encode(hash.finalize()) == expected,
        "Component checksum mismatch"
    );
    Ok(file)
}
#[cfg(any(target_os = "linux", test))]
pub fn verify(dir: &Path) -> Result<Vec<File>> {
    ensure!(
        cfg!(target_arch = "x86_64") && dir == Path::new(COMPONENT_DIR),
        "Linux amd64 components required"
    );
    for parent in dir.ancestors() {
        let meta = parent
            .symlink_metadata()
            .context("Install mymfc-mining 1.10.2")?;
        ensure!(
            meta.is_dir() && meta.uid() == 0 && meta.mode() & 0o022 == 0,
            "Unsafe component directory"
        );
    }
    verify_files(dir, &PINS, 0)
}

pub(super) fn verify_files(dir: &Path, pins: &[(&str, &str)], owner: u32) -> Result<Vec<File>> {
    pins.iter()
        .map(|&(name, expected)| {
            let f = File::options()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(dir.join(name))
                .with_context(|| format!("Missing {name}"))?;
            let meta = f.metadata()?;
            ensure!(
                meta.is_file()
                    && meta.uid() == owner
                    && meta.mode() & 0o6022 == 0
                    && (name.ends_with(".json") || meta.mode() & 1 != 0),
                "Unsafe permissions for {name}"
            );
            check(f, expected).with_context(|| format!("Integrity check failed for {name}"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        os::unix::fs::{PermissionsExt, symlink},
    };

    #[test]
    fn system_path_and_package_pins() {
        assert!(verify(Path::new(".")).is_err());
        let script = include_str!("../../../../scripts/build-linux-components.sh");
        for (name, hash) in PINS {
            assert!(script.contains(&format!("{hash}  {name}")));
        }
    }

    #[test]
    fn missing_changed_and_unsafe_components_fail_closed() {
        let dir = std::env::temp_dir().join(format!("mymfc-components-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let owner = dir.metadata().unwrap().uid();
        let digest = hex::encode(Sha256::digest(b"fixture"));
        let pins = PINS.map(|(name, _)| (name, digest.as_str()));
        let verify = || verify_files(&dir, &pins, owner);
        for (name, _) in pins {
            let path = dir.join(name);
            fs::write(&path, b"fixture").unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        assert_eq!(verify().unwrap().len(), 3);
        assert!(verify_files(&dir, &pins, owner.wrapping_add(1)).is_err());
        for (name, _) in pins {
            let path = dir.join(name);
            fs::write(&path, b"changed").unwrap();
            assert_eq!(
                verify().unwrap_err().to_string(),
                format!("Integrity check failed for {name}")
            );
            fs::write(&path, b"fixture").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o777)).unwrap();
            assert!(verify().is_err());
            fs::remove_file(&path).unwrap();
            assert_eq!(verify().unwrap_err().to_string(), format!("Missing {name}"));
            symlink(dir.join(if name == NODE { CUDA } else { NODE }), &path).unwrap();
            assert!(verify().is_err());
            fs::remove_file(&path).unwrap();
            fs::write(&path, b"fixture").unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
