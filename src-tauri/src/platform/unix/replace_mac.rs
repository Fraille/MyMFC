use super::*;
use anyhow::Context;
use std::{ffi::CString, os::unix::ffi::OsStrExt, path::Path};
use tempfile::TempDir;

fn check(cmd: &mut Command) -> Result<()> {
    ensure!(cmd.status()?.success(), "Bundle operation failed");
    Ok(())
}
fn verify(app: &Path, version: &str) -> Result<()> {
    ensure!(app.symlink_metadata()?.is_dir(), "Not an app");
    for (key, value) in [
        ("CFBundleIdentifier", "com.fraille.mymfc.preview"),
        ("CFBundleShortVersionString", version),
        ("CFBundleExecutable", "mymfc"),
    ] {
        let output = Command::new("/usr/bin/plutil")
            .args(["-extract", key, "raw"])
            .arg(app.join("Contents/Info.plist"))
            .output()?;
        ensure!(
            output.status.success() && String::from_utf8(output.stdout)?.trim() == value,
            "Unexpected app identity"
        );
    }
    // Release bundles are thin little-endian Mach-O 64 ARM64. Do not require Xcode.
    let mut header = [0; 8];
    fs::File::open(app.join("Contents/MacOS/mymfc"))?.read_exact(&mut header)?;
    ensure!(
        header == [0xcf, 0xfa, 0xed, 0xfe, 12, 0, 0, 1],
        "Unexpected executable architecture"
    );
    check(
        Command::new("/usr/bin/codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(app),
    )
}
pub(super) struct Plan {
    app: PathBuf,
    staged: Option<TempDir>,
    swapped: bool,
}
impl Plan {
    pub(super) fn prepare(exe: &Path, pkg: &Package) -> Result<Self> {
        let app = exe.ancestors().nth(3).context("Missing bundle")?.to_owned();
        let parent = app.parent().context("Missing applications folder")?;
        let home = PathBuf::from(std::env::var_os("HOME").context("Missing home")?);
        ensure!(
            (parent == Path::new("/Applications") || parent == home.join("Applications"))
                && app.file_name().is_some_and(|n| n == "MyMFC.app")
                && exe == app.join("Contents/MacOS/mymfc"),
            "Install in Applications"
        );
        let dir = stage(pkg)?;
        let mount = dir.path().join("volume");
        fs::create_dir(&mount)?;
        let staged = tempfile::Builder::new()
            .prefix(".MyMFC-")
            .tempdir_in(parent)?;
        let next = staged.path().join("MyMFC.app");
        check(
            Command::new("/usr/bin/hdiutil")
                .args([
                    "attach",
                    "-readonly",
                    "-nobrowse",
                    "-noautoopen",
                    "-quiet",
                    "-mountpoint",
                ])
                .arg(&mount)
                .arg(dir.path().join(filename(&pkg.tag))),
        )?;
        let source = mount.join("MyMFC.app");
        let copy = verify(&source, &pkg.tag[1..])
            .and_then(|_| check(Command::new("/usr/bin/ditto").arg(source).arg(&next)));
        check(
            Command::new("/usr/bin/hdiutil")
                .args(["detach", "-quiet"])
                .arg(&mount),
        )?;
        copy?;
        verify(&next, &pkg.tag[1..])?;
        Ok(Self {
            app,
            staged: Some(staged),
            swapped: false,
        })
    }
    fn exchange(&self) -> Result<()> {
        let other = self
            .staged
            .as_ref()
            .context("Missing rollback")?
            .path()
            .join("MyMFC.app");
        let a = CString::new(self.app.as_os_str().as_bytes())?;
        let b = CString::new(other.as_os_str().as_bytes())?;
        // Both paths are on the same volume. Neither name disappears during the swap.
        if unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) } != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(())
    }
}
impl Replace for Plan {
    fn apply(&mut self) -> Result<()> {
        self.exchange()?;
        self.swapped = true;
        Ok(())
    }
    fn restore(&mut self) -> Result<()> {
        ensure!(self.swapped, "Original unchanged");
        self.exchange().inspect_err(|_| {
            if let Some(dir) = self.staged.take() {
                let _ = dir.keep();
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exchanges_and_restores_entire_bundle_on_failed_boot() {
        let root = tempfile::tempdir().unwrap();
        let staged = tempfile::tempdir_in(root.path()).unwrap();
        let app = root.path().join("MyMFC.app");
        let next = staged.path().join("MyMFC.app");
        for (dir, version) in [(&app, "old"), (&next, "new")] {
            fs::create_dir(dir).unwrap();
            fs::write(dir.join("version"), version).unwrap();
        }
        let mut plan = Plan {
            app: app.clone(),
            staged: Some(staged),
            swapped: false,
        };
        let result = transact(&mut plan, || {
            assert_eq!(fs::read(app.join("version"))?, b"new");
            anyhow::bail!("simulated startup error")
        });
        assert_eq!(result, Outcome::Restored);
        assert_eq!(fs::read(app.join("version")).unwrap(), b"old");
    }
}
