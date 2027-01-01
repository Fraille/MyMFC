use super::*;
use std::path::Path;
use tempfile::TempDir;

fn installed(version: &str) -> bool {
    Command::new("/usr/bin/dpkg-query")
        .args([
            "-W",
            "-f=${db:Status-Status} ${Version} ${Architecture}",
            "my-mfc",
        ])
        .output()
        .is_ok_and(|out| {
            out.status.success() && out.stdout == format!("installed {version} amd64").as_bytes()
        })
}

struct Deb {
    dir: TempDir,
    package: Package,
}
impl Deb {
    fn new(package: Package) -> Result<Self> {
        let dir = stage(&package)?;
        let deb = Self { dir, package };
        for (key, value) in [
            ("Package", "my-mfc"),
            ("Architecture", "amd64"),
            ("Version", &deb.package.tag[1..]),
        ] {
            let out = Command::new("/usr/bin/dpkg-deb")
                .arg("--field")
                .arg(deb.path())
                .arg(key)
                .output()?;
            ensure!(
                out.status.success() && String::from_utf8(out.stdout)?.trim() == value,
                "Wrong Debian package"
            );
        }
        Ok(deb)
    }
    fn path(&self) -> PathBuf {
        self.dir.path().join(filename(&self.package.tag))
    }
    fn install(&self) -> Result<()> {
        ensure!(
            fs::read(self.path())? == self.package.bytes,
            "Package changed"
        );
        // Only dpkg runs as root. No shell, elevated application or credential collection.
        let status = Command::new("/usr/bin/pkexec")
            .args(["--disable-internal-agent", "/usr/bin/dpkg", "--install"])
            .arg(self.path())
            .stdin(Stdio::null())
            .status()?;
        ensure!(
            status.success() && installed(&self.package.tag[1..]),
            "Package installation failed"
        );
        Ok(())
    }
}
pub(super) struct Plan {
    old: Deb,
    next: Deb,
}
impl Plan {
    pub(super) fn prepare(exe: &Path, pkg: &Package) -> Result<Self> {
        ensure!(
            exe == Path::new("/usr/bin/mymfc")
                && installed(VERSION)
                && Path::new("/usr/bin/pkexec").is_file(),
            "Expected installed MyMFC"
        );
        let old = super::super::fetch(format!("v{VERSION}"), None)?;
        old.authenticate()?;
        let old = Deb::new(old)?;
        let next = Deb::new(pkg.clone())?;
        Ok(Self { old, next })
    }
}
impl Replace for Plan {
    fn apply(&mut self) -> Result<()> {
        ensure!(installed(VERSION), "Package changed");
        self.next.install()
    }
    fn restore(&mut self) -> Result<()> {
        if installed(VERSION) {
            anyhow::bail!("Original still installed")
        }
        self.old.install()
    }
}
