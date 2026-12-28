//! GitHub discovery is advisory. Tauri authenticates installer bytes and version.
use crate::{App, network};
use anyhow::{Result, ensure};
use serde::Deserialize;
use serde_json::Value;
use std::{
    io::Read,
    sync::{Mutex, atomic::Ordering},
    time::Duration,
};
use tauri_plugin_updater::{Update, UpdaterExt};

const RELEASES: &str = "https://api.github.com/repos/Fraille/MyMFC/releases?per_page=30";
const CURRENT: &str = concat!("v", env!("CARGO_PKG_VERSION"));

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    state: String,
    size: u64,
}

// Only accept this project's vX.Y.Z and vX.Y.Z-dev.N formats.
// A stable build sorts after all previews of the same version.
fn key(tag: &str) -> Option<([u32; 3], u64)> {
    fn number(s: &str) -> Option<u32> {
        let n = s.parse::<u32>().ok()?;
        (s == n.to_string()).then_some(n)
    }
    let tag = tag.strip_prefix('v')?;
    let (base, rank) = match tag.split_once("-dev.") {
        Some((base, n)) => (base, u64::from(number(n)?)),
        None => (tag, u64::MAX),
    };
    let mut parts = base.split('.');
    let version = [
        number(parts.next()?)?,
        number(parts.next()?)?,
        number(parts.next()?)?,
    ];
    parts.next().is_none().then_some((version, rank))
}
fn newest(data: Value, preview: bool) -> Result<Option<String>> {
    let releases: Vec<Release> = serde_json::from_value(data)?;
    let current = key(CURRENT).ok_or_else(|| anyhow::anyhow!("Invalid build version"))?;
    let latest = releases
        .into_iter()
        .filter_map(|r| {
            let k = key(&r.tag_name)?;
            if r.draft || (!preview && r.prerelease) || r.prerelease != (k.1 != u64::MAX) {
                return None;
            }
            let installer = format!("MyMFC_{}_x64-setup.exe", &r.tag_name[1..]);
            let legacy = format!("MyMFC_{}.{}.{}_x64-setup.exe", k.0[0], k.0[1], k.0[2]);
            r.assets
                .iter()
                .any(|a| {
                    (a.name == installer || a.name == legacy) && a.state == "uploaded" && a.size > 0
                })
                .then_some((k, r.tag_name))
        })
        .max();
    ensure!(!preview || latest.is_some(), "No applicable releases");
    Ok(latest.filter(|(k, _)| *k > current).map(|(_, tag)| tag))
}
fn fetch(http: &reqwest::blocking::Client, preview: bool) -> Result<Option<String>> {
    let response = http
        .get(RELEASES)
        .header("User-Agent", "MyMFC-Windows")
        .header("Accept", "application/vnd.github+json")
        .send()?;
    ensure!(response.status().is_success(), "GitHub unavailable");
    newest(network::read(response)?, preview)
}
#[tauri::command]
pub async fn check_updates(
    rig: App<'_>,
    preview: bool,
    notify: bool,
) -> Result<Option<String>, String> {
    let http = rig.http.clone();
    let tag = tauri::async_runtime::spawn_blocking(move || fetch(&http, preview))
        .await
        .map_err(|_| "Update check interrupted")?
        .map_err(|_| "Could not check GitHub. Try again later.")?;
    if notify && tag.is_some() {
        rig.alerts.emit(crate::notifications::Event::Update);
    }
    Ok(tag)
}
struct Package {
    tag: String,
    update: Update,
    bytes: Vec<u8>,
}
static READY: Mutex<Option<Package>> = Mutex::new(None);
static DOWNLOAD: Mutex<()> = Mutex::new(());
const LIMIT: u64 = 128 * 1024 * 1024;
fn prepare(app: tauri::AppHandle, tag: String) -> Result<(u64, String)> {
    let _lock = DOWNLOAD.try_lock().map_err(|_| anyhow::anyhow!("Busy"))?;
    ensure!(key(&tag) > key(CURRENT), "Invalid version");
    let base = format!("https://github.com/Fraille/MyMFC/releases/download/{tag}");
    let endpoint = format!("{base}/latest.json");
    let http = reqwest::blocking::Client::builder()
        .https_only(true)
        .timeout(Duration::from_secs(90))
        .redirect(reqwest::redirect::Policy::custom(|a| {
            if a.previous().len() < 4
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
    let manifest = network::read(http.get(&endpoint).send()?)?;
    let updater = app
        .updater_builder()
        .endpoints(vec![endpoint.parse()?])?
        .restart_after_install(true)
        .build()?;
    let update = updater
        .restore_update(manifest)?
        .ok_or_else(|| anyhow::anyhow!("Not newer"))?;
    ensure!(
        update.version == tag[1..]
            && update.download_url.as_str()
                == format!("{base}/MyMFC_{}_x64-setup.exe", update.version),
        "Unexpected installer"
    );
    let response = http
        .get(update.download_url.clone())
        .send()?
        .error_for_status()?;
    ensure!(
        response.content_length().is_none_or(|n| n <= LIMIT),
        "Too large"
    );
    let mut bytes = Vec::new();
    response.take(LIMIT + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= LIMIT && bytes.starts_with(b"MZ"),
        "Invalid installer"
    );
    update.verify(&bytes)?;
    let info = (
        bytes.len() as u64,
        update
            .body
            .as_deref()
            .unwrap_or_default()
            .chars()
            .take(500)
            .collect(),
    );
    *READY.lock().unwrap() = Some(Package { tag, update, bytes });
    Ok(info)
}
#[tauri::command]
pub async fn download_update(app: tauri::AppHandle, tag: String) -> Result<(u64, String), String> {
    tauri::async_runtime::spawn_blocking(move || prepare(app, tag))
        .await
        .map_err(|_| "Download interrupted")?
        .map_err(|_| {
            "Cannot verify this update. Check the connection and signed release files.".into()
        })
}

fn installed() -> bool {
    use windows_sys::Win32::System::Registry::*;
    let mut buf = [0u16; 1024];
    let mut size = std::mem::size_of_val(&buf) as u32;
    // SAFETY: local buffer sized in bytes, registry API returns a terminated REG_SZ.
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            windows_sys::w!("Software\\Fraille\\MyMFC"),
            std::ptr::null(),
            RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if result != 0 || size < 4 {
        return false;
    }
    let dir = String::from_utf16_lossy(&buf[..size as usize / 2 - 1]);
    std::env::current_exe().is_ok_and(|exe| exe.parent() == Some(std::path::Path::new(&dir)))
}
#[tauri::command]
pub async fn install_update(
    window: tauri::WebviewWindow,
    rig: App<'_>,
    tag: String,
) -> Result<(), String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    if !installed() {
        return Err(
            "Install MyMFC with Windows Setup first. Portable copies require manual updates."
                .into(),
        );
    }
    if window.label() != "main"
        || !window.is_focused().unwrap_or(false)
        || key(&tag) <= key(CURRENT)
    {
        return Err("Return to MyMFC to confirm.".into());
    }
    let owner = window.hwnd().map_err(|_| "Window unavailable")?.0 as usize;
    let state = rig.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = READY.try_lock().map_err(|_| "Update busy")?;
        let pkg = guard
            .as_ref()
            .filter(|p| p.tag == tag)
            .ok_or("Download the update first.")?;
        let message = format!("Install MyMFC {tag} and restart now?")
            .encode_utf16()
            .chain([0])
            .collect::<Vec<_>>();
        // SAFETY: valid owner and terminated strings for this synchronous prompt.
        if unsafe {
            MessageBoxW(
                owner as _,
                message.as_ptr(),
                windows_sys::w!("MyMFC Update"),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
            )
        } != IDYES
        {
            return Err("Installation cancelled.".into());
        }
        let wait = "Finish wallet operations, pending transfers and mining before updating.";
        let _send = crate::transfer::SEND.try_lock().map_err(|_| wait)?;
        let _wallet = crate::vault::BUSY.try_lock().map_err(|_| wait)?;
        if crate::transfer::has_pending(&state.root).unwrap_or(true) {
            return Err(wait.into());
        }
        {
            let live = state.live.lock().unwrap();
            if live.active() || state.exiting.swap(true, Ordering::AcqRel) {
                return Err(wait.into());
            }
        }
        let result = pkg.update.install(&pkg.bytes);
        state.exiting.store(false, Ordering::Release);
        guard.take();
        result.map_err(|_| "Could not verify or start the installer.".into())
    })
    .await
    .map_err(|_| "Installation interrupted")?
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn release(tag: &str) -> Value {
        let base = tag.trim_start_matches('v').split('-').next().unwrap();
        json!({"tag_name":tag,"draft":false,"prerelease":tag.contains("-dev."),"assets":[{"name":format!("MyMFC_{base}_x64-setup.exe"),"state":"uploaded","size":123}]})
    }
    #[test]
    #[ignore = "Requires a local signing fixture or built installer"]
    fn signed_fixture() {
        use tauri::test::{mock_builder, mock_context, noop_assets};
        let path = std::env::var("MYMFC_VERIFY_FILE").unwrap();
        let version = std::env::var("MYMFC_VERIFY_VERSION").unwrap();
        let mut data = std::fs::read(&path).unwrap();
        let sig = std::fs::read_to_string(format!("{path}.sig")).unwrap();
        let conf: Value = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tauri.conf.json"
        )))
        .unwrap();
        let public = std::env::var("MYMFC_TEST_PUBLIC").unwrap_or_else(|_| {
            conf["plugins"]["updater"]["pubkey"]
                .as_str()
                .unwrap()
                .to_owned()
        });
        let mut context = mock_context(noop_assets());
        context.config_mut().plugins.0.insert(
            "updater".into(),
            json!({"pubkey":public,"requireSignedVersion":true}),
        );
        let app = mock_builder()
            .plugin(tauri_plugin_updater::Builder::new().build())
            .build(context)
            .unwrap();
        let updater = app
            .updater_builder()
            .target("windows-x86_64")
            .endpoints(vec!["https://example.invalid/latest.json".parse().unwrap()])
            .unwrap()
            .version_comparator(|_, _| true)
            .build()
            .unwrap();
        let restore = |v: &str| {
            updater.restore_update(json!({"version":v,"platforms":{"windows-x86_64":{"url":"https://example.invalid/test.exe","signature":sig.trim()}}})).unwrap().unwrap()
        };
        let update = restore(&version);
        update.verify(&data).unwrap();
        assert!(restore("999.1.1").verify(&data).is_err());
        data[0] ^= 1;
        assert!(update.verify(&data).is_err());
    }
    #[test]
    fn order_and_channel() {
        assert_eq!(
            newest(json!([release("v9.0.0-dev.3")]), false).unwrap(),
            None
        );
        assert!(key("v0.7.0-dev.10") > key("v0.7.0-dev.2"));
        assert!(key("v0.7.0") > key("v0.7.0-dev.10"));
        assert_eq!(newest(json!([release(CURRENT)]), true).unwrap(), None);
        assert_eq!(
            newest(
                json!([
                    release("v3.0.0-dev.9"),
                    release("v3.0.0"),
                    release("v2.9.0")
                ]),
                true
            )
            .unwrap()
            .as_deref(),
            Some("v3.0.0")
        );
    }
    #[test]
    fn reject_incomplete_or_unrelated_releases() {
        for tag in [
            "v1.02.3",
            "v1.0.0/extra",
            "v1.0.0-dev.3?",
            "v1.0.0-beta",
            "v1.0.0.4",
        ] {
            assert!(key(tag).is_none());
        }
        let mut draft = release("v9.0.0");
        draft["draft"] = json!(true);
        let mut missing = release("v8.0.0");
        missing["assets"] = json!([]);
        assert!(newest(json!([draft, missing]), true).is_err());
        assert!(newest(json!({"message":"offline"}), true).is_err());
    }
    #[test]
    #[ignore = "Read-only public GitHub release check"]
    fn github() {
        fetch(&network::client().unwrap(), true).unwrap();
    }
}
