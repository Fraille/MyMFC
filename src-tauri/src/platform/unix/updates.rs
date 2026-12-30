//! GitHub supplies discovery only. A Tauri signature binds bytes, version and package name.
use crate::{
    App, network, platform,
    release::{Release, key},
};
use anyhow::{Context, Result, ensure};
use base64::prelude::*;
use minisign_verify::{PublicKey, Signature};
use std::{
    io::{Read, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    sync::{Mutex, atomic::Ordering},
    time::Duration,
};
use tauri::Manager;

#[path = "restart.rs"]
pub(crate) mod restart;

#[tauri::command]
pub fn update_ready() {
    restart::ready();
}

const RELEASES: &str = "https://api.github.com/repos/Fraille/MyMFC/releases?per_page=30";
const LIMIT: u64 = 128 * 1024 * 1024;
const SIG_LIMIT: u64 = 4096;
#[cfg(target_os = "macos")]
const SUFFIX: &str = "aarch64.dmg";
#[cfg(target_os = "linux")]
const SUFFIX: &str = "amd64.deb";

fn filename(tag: &str) -> String {
    format!("MyMFC_{}_{SUFFIX}", &tag[1..])
}

fn newer(tag: &str, current: &str) -> Result<bool> {
    ensure!(
        cfg!(any(
            all(target_os = "macos", target_arch = "aarch64"),
            all(target_os = "linux", target_arch = "x86_64")
        )),
        "Unsupported package architecture"
    );
    let current = key(current).context("Invalid installed version")?;
    Ok(key(tag).is_some_and(|k| k > current))
}
fn newest(data: serde_json::Value, preview: bool, current: &str) -> Result<Option<String>> {
    let releases: Vec<Release> = serde_json::from_value(data)?;
    let mut latest = None;
    for r in releases {
        let Some(rank) = key(&r.tag_name) else {
            continue;
        };
        if r.draft
            || (!preview && r.prerelease)
            || r.prerelease != (rank.1 != u64::MAX)
            || !newer(&r.tag_name, current)?
        {
            continue;
        }
        let file = filename(&r.tag_name);
        let available = |name: &str, limit| {
            r.assets
                .iter()
                .any(|a| a.name == name && a.state == "uploaded" && (1..=limit).contains(&a.size))
        };
        if available(&file, LIMIT) && available(&format!("{file}.sig"), SIG_LIMIT) {
            latest = latest.max(Some((rank, r.tag_name)));
        }
    }
    Ok(latest.map(|(_, tag)| tag))
}
fn current(app: &tauri::AppHandle) -> String {
    // The platform overlay overrides the shared Windows Cargo version.
    format!("v{}", app.package_info().version)
}
#[tauri::command]
pub async fn check_updates(
    app: tauri::AppHandle,
    rig: App<'_>,
    preview: bool,
    notify: bool,
) -> Result<Option<String>, String> {
    let http = rig.http.clone();
    let installed = current(&app);
    let tag = tauri::async_runtime::spawn_blocking(move || {
        let response = http
            .get(RELEASES)
            .header("User-Agent", "MyMFC")
            .header("Accept", "application/vnd.github+json")
            .send()?;
        ensure!(response.status().is_success(), "GitHub unavailable");
        newest(network::read(response)?, preview, &installed)
    })
    .await
    .map_err(|_| "Update check interrupted")?
    .map_err(|_| "Could not check GitHub.")?;
    if notify && tag.is_some() {
        rig.alerts.emit(crate::notifications::Event::Update);
    }
    Ok(tag)
}

#[derive(Clone)]
struct Package {
    tag: String,
    bytes: Vec<u8>,
    signature: String,
}
static READY: Mutex<Option<Package>> = Mutex::new(None);

fn verify_signature(
    public: &str,
    signature: &str,
    bytes: &[u8],
    file: &str,
    version: &str,
) -> Result<()> {
    let decode =
        |s: &str| -> Result<String> { Ok(String::from_utf8(BASE64_STANDARD.decode(s.trim())?)?) };
    let key = PublicKey::decode(&decode(public)?)?;
    let sig = Signature::decode(&decode(signature)?)?;
    key.verify(bytes, &sig, false)?;
    let mut fields = sig.trusted_comment().split('\t');
    ensure!(
        fields.next().is_some_and(|t| t.starts_with("timestamp:"))
            && fields.next().and_then(|f| f.strip_prefix("file:")) == Some(file)
            && fields.next().and_then(|v| v.strip_prefix("version:")) == Some(version)
            && fields.next().is_none(),
        "Incorrect signed package identity"
    );
    Ok(())
}
impl Package {
    fn verify(&self, installed: &str) -> Result<()> {
        ensure!(newer(&self.tag, installed)?, "Invalid version");
        self.authenticate()
    }
    fn authenticate(&self) -> Result<()> {
        ensure!(key(&self.tag).is_some(), "Invalid tag");
        let data = &self.bytes;
        ensure!(data.len() as u64 <= LIMIT, "Oversized package");
        #[cfg(target_os = "linux")]
        ensure!(
            data.starts_with(b"!<arch>\ndebian-binary"),
            "Expected a Debian package"
        );
        #[cfg(target_os = "macos")]
        ensure!(
            data.len() >= 512 && data[data.len() - 512..].starts_with(b"koly"),
            "Expected a UDIF disk image"
        );
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../../../tauri.conf.json"))?;
        verify_signature(
            config["plugins"]["updater"]["pubkey"]
                .as_str()
                .context("Missing key")?,
            &self.signature,
            data,
            &filename(&self.tag),
            &self.tag[1..],
        )
    }
}
fn bounded(input: impl Read, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    input.take(limit + 1).read_to_end(&mut bytes)?;
    ensure!((1..=limit).contains(&(bytes.len() as u64)), "Invalid size");
    Ok(bytes)
}
fn prepare(tag: String, installed: String) -> Result<(u64, String)> {
    ensure!(newer(&tag, &installed)?, "Invalid version");
    let mut slot = READY.try_lock().map_err(|_| anyhow::anyhow!("Busy"))?;
    slot.take();
    let pkg = fetch(tag)?;
    pkg.verify(&installed)?;
    let size = pkg.bytes.len() as u64;
    *slot = Some(pkg);
    Ok((size, String::new()))
}

fn fetch(tag: String) -> Result<Package> {
    ensure!(key(&tag).is_some(), "Invalid tag");
    let client = reqwest::blocking::Client::builder()
        .https_only(true)
        .timeout(Duration::from_secs(120))
        .redirect(reqwest::redirect::Policy::custom(|a| {
            if a.previous().len() < 4
                && a.url().scheme() == "https"
                && matches!(
                    a.url().host_str(),
                    Some(
                        "github.com"
                            | "release-assets.githubusercontent.com"
                            | "objects.githubusercontent.com"
                    )
                )
            {
                a.follow()
            } else {
                a.stop()
            }
        }))
        .build()?;
    let url = format!(
        "https://github.com/Fraille/MyMFC/releases/download/{tag}/{}",
        filename(&tag)
    );
    let get = |url: &str, limit: u64| -> Result<Vec<u8>> {
        let response = client.get(url).header("User-Agent", "MyMFC").send()?;
        ensure!(
            response.status() == reqwest::StatusCode::OK
                && response.content_length().is_none_or(|n| n <= limit),
            "Invalid response"
        );
        bounded(response, limit)
    };
    let signature = String::from_utf8(get(&format!("{url}.sig"), SIG_LIMIT)?)?;
    let bytes = get(&url, LIMIT)?;
    Ok(Package {
        tag,
        bytes,
        signature,
    })
}
#[tauri::command]
pub async fn download_update(app: tauri::AppHandle, tag: String) -> Result<(u64, String), String> {
    tauri::async_runtime::spawn_blocking(move || prepare(tag, current(&app)))
        .await
        .map_err(|_| "Download interrupted")?
        .map_err(|_| "Cannot verify this update.".into())
}

fn stage(pkg: &Package) -> Result<tempfile::TempDir> {
    let dir = tempfile::Builder::new()
        .prefix("MyMFC-update-")
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(dir.path().join(filename(&pkg.tag)))?;
    file.write_all(&pkg.bytes)?;
    file.sync_all()?;
    Ok(dir)
}
const WAIT: &str = "Finish wallet operations, pending transfers and mining before updating.";

fn reserve_exit(state: &crate::Rig) -> Result<(), String> {
    if crate::transfer::has_pending(&state.root).unwrap_or(true) {
        return Err(WAIT.into());
    }
    let live = state.live.lock().unwrap();
    if live.active() || state.exiting.swap(true, Ordering::AcqRel) {
        return Err(WAIT.into());
    }
    Ok(())
}

#[tauri::command]
pub async fn install_update(
    window: tauri::WebviewWindow,
    rig: App<'_>,
    tag: String,
) -> Result<(), String> {
    let app = window.app_handle().clone();
    let owner = platform::dialog_owner(&window)?;
    let state = rig.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut slot = READY.try_lock().map_err(|_| "Update busy")?;
        let pkg = slot
            .as_ref()
            .filter(|p| p.tag == tag)
            .ok_or("Download the update first.")?;
        pkg.verify(&current(&app)).map_err(|_| "Update verification failed.")?;
        if state.live.lock().unwrap().active() {
            return Err(WAIT.into());
        }
        let message = format!(
            "Install {} and restart MyMFC? The updater will try to restore the previous version if startup fails. On Ubuntu, approve system prompts for installation and recovery.",
            filename(&tag)
        );
        if !platform::confirm_update(owner, &message) {
            return Err("Installation cancelled.".into());
        }
        if crate::transfer::has_pending(&state.root).unwrap_or(true) {
            return Err(WAIT.into());
        }
        let mut worker=restart::launch(pkg).map_err(|_| "Update preparation failed. Check the installation location, free space and availability of the previous release. No changes were applied.")?;
        // Preparation may involve a download. Recheck all gates immediately before commit.
        let _send = crate::transfer::SEND.try_lock().map_err(|_| WAIT)?;
        let _wallet = crate::vault::BUSY.try_lock().map_err(|_| WAIT)?;
        reserve_exit(&state)?;
        if worker.write_all(&[2]).is_err() {
            state.exiting.store(false, Ordering::Release);
            return Err("Update helper unavailable.".into());
        }
        slot.take();
        app.exit(0);
        Ok(())
    })
    .await
    .map_err(|_| "Installation interrupted")?
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn signed_asset_pairs_and_channels() {
        let release = |tag: &str| {
            let name = filename(tag);
            json!({"tag_name":tag,"draft":false,"prerelease":tag.contains("-dev."),"assets":[
                {"name":name,"size":1024,"state":"uploaded"},
                {"name":format!("{name}.sig"),"size":500,"state":"uploaded"}
            ]})
        };
        let current = "v0.9.1-dev.4";
        let mut invalid = vec![release("v1.0.0"); 6];
        invalid[0]["draft"] = json!(true);
        invalid[1]["assets"][0]["size"] = json!(LIMIT + 1);
        invalid[2]["assets"][1]["state"] = json!("new");
        invalid[3]["assets"][0]["name"] = json!("other.deb");
        invalid[4]["assets"][1]["name"] = json!("unrelated.sig");
        invalid[5]["prerelease"] = json!(true);
        assert_eq!(newest(json!(invalid), true, current).unwrap(), None);
        let releases = json!([
            release("v0.9.1-dev.10"),
            release("v0.9.1-dev.5"),
            release("v0.9.0")
        ]);
        assert_eq!(
            newest(releases.clone(), true, current).unwrap().as_deref(),
            Some("v0.9.1-dev.10")
        );
        assert_eq!(newest(releases, false, current).unwrap(), None);
        assert_eq!(
            newest(json!([release("v0.9.1")]), false, current)
                .unwrap()
                .as_deref(),
            Some("v0.9.1")
        );
        for tag in [
            current,
            "v0.9.1-dev.3",
            "v1.00.1",
            "v1.0.0/../x",
            "v1.0.0-dev.1?x",
        ] {
            assert!(!newer(tag, current).unwrap());
        }
    }

    #[test]
    fn tauri_signature_binds_version_name_and_bytes() {
        // Disposable offline signer. Only the public key and signature are retained.
        let public = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEI0NkZCRDhEMjU3Qjc1QUYKUldTdmRYc2xqYjF2dE1kN2RrRjFNaTJpZ2dCazY0bGZIdk9FSmhZOFB0eGorYnpSYmJiNXZKd3EK";
        let signature = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVTdmRYc2xqYjF2dEc4R1AyWmxoL3FWbERJZm9GSC9JdldDOGVpMnI5TjBYYVoyUyswRkhJWDdiaUtVSmFobmh5T1RjWktTbkxoQS9MRVJHbGJwYVJraXJEK09WaFErUUFjPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4NTg0NTEzCWZpbGU6TXlNRkNfMS4yLjNfYW1kNjQuZGViCXZlcnNpb246MS4yLjMKOVJEVkdZbUZQVTFkQUthRVJNTDM1eEYxVUlmU2FkMEduMUtUVEhJc2lzZ05JeEpPbGkrMVFyOEtORHQvY1BqKzAyVFdGbkZtV294a3pKbE0vS25uQmc9PQo=";
        let data = b"!<arch>\ndebian-binary   offline fixture";
        let name = "MyMFC_1.2.3_amd64.deb";
        verify_signature(public, signature, data, name, "1.2.3").unwrap();
        assert!(verify_signature(public, signature, data, name, "1.2.4").is_err());
        assert!(verify_signature(public, signature, data, "other.dmg", "1.2.3").is_err());
        assert!(verify_signature(public, signature, b"modified", name, "1.2.3").is_err());
        assert!(verify_signature(public, "invalid", data, name, "1.2.3").is_err());
    }

    #[test]
    fn private_staging_and_size_limits() {
        use std::os::unix::fs::MetadataExt;
        assert!(bounded(&b""[..], 4).is_err());
        assert!(bounded(&b"12345"[..], 4).is_err());
        let pkg = Package {
            tag: "v1.0.0".into(),
            bytes: bounded(&b"1234"[..], 4).unwrap(),
            signature: String::new(),
        };
        let dir = stage(&pkg).unwrap();
        let file = dir.path().join(filename(&pkg.tag));
        assert_eq!(dir.path().metadata().unwrap().mode() & 0o077, 0);
        assert_eq!(file.metadata().unwrap().mode() & 0o077, 0);
        assert_eq!(std::fs::read(&file).unwrap(), pkg.bytes);
        drop(dir);
        assert!(!file.exists());
    }

    #[test]
    fn pending_transfer_and_active_session_prevent_exit() {
        let dir = tempfile::tempdir().unwrap();
        let state = crate::Rig::new(
            dir.path().into(),
            std::fs::File::open("/dev/null").unwrap(),
            crate::Store::open(std::path::Path::new(":memory:")).unwrap(),
        )
        .unwrap();
        let db = crate::vault::open(dir.path()).unwrap();
        assert!(!crate::transfer::has_pending(dir.path()).unwrap());
        db.execute_batch("INSERT INTO transfers VALUES ('fixture','test',1,'{}')")
            .unwrap();
        assert!(reserve_exit(&state).is_err());
        db.execute_batch("DELETE FROM transfers").unwrap();
        state
            .live
            .lock()
            .unwrap()
            .begin(&crate::Config::default())
            .unwrap();
        assert!(reserve_exit(&state).is_err());
        state.live.lock().unwrap().finish(None);
        assert!(reserve_exit(&state).is_ok());
        assert!(reserve_exit(&state).is_err());
    }
}
