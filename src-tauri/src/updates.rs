//! Read-only discovery. No downloaded URL, checksum or signature is trusted as code.
use crate::{App, network};
use anyhow::{Result, ensure};
use serde::Deserialize;
use serde_json::Value;

const RELEASES: &str = "https://api.github.com/repos/Fraille/MyMFC/releases?per_page=30";
const CURRENT: &str = concat!("v", env!("CARGO_PKG_VERSION"), "-dev.1");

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
fn newest(data: Value) -> Result<Option<String>> {
    let releases: Vec<Release> = serde_json::from_value(data)?;
    let current = key(CURRENT).ok_or_else(|| anyhow::anyhow!("Invalid build version"))?;
    let latest = releases
        .into_iter()
        .filter_map(|r| {
            let k = key(&r.tag_name)?;
            if r.draft || r.prerelease != (k.1 != u64::MAX) {
                return None;
            }
            let [x, y, z] = k.0;
            let installer = format!("MyMFC_{x}.{y}.{z}_x64-setup.exe");
            r.assets
                .iter()
                .any(|a| a.name == installer && a.state == "uploaded" && a.size > 0)
                .then_some((k, r.tag_name))
        })
        .max();
    ensure!(latest.is_some(), "No applicable releases");
    Ok(latest.filter(|(k, _)| *k > current).map(|(_, tag)| tag))
}
fn fetch(http: &reqwest::blocking::Client) -> Result<Option<String>> {
    let response = http
        .get(RELEASES)
        .header("User-Agent", "MyMFC-Windows")
        .header("Accept", "application/vnd.github+json")
        .send()?;
    ensure!(response.status().is_success(), "GitHub unavailable");
    newest(network::read(response)?)
}
#[tauri::command]
pub async fn check_updates(rig: App<'_>) -> Result<Option<String>, String> {
    let http = rig.http.clone();
    tauri::async_runtime::spawn_blocking(move || fetch(&http))
        .await
        .map_err(|_| "Update check interrupted")?
        .map_err(|_| "Could not check GitHub. Try again later.".into())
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
    fn order_and_channel() {
        assert!(key("v0.7.0-dev.10") > key("v0.7.0-dev.2"));
        assert!(key("v0.7.0") > key("v0.7.0-dev.10"));
        assert_eq!(newest(json!([release(CURRENT)])).unwrap(), None);
        assert_eq!(
            newest(json!([
                release("v3.0.0-dev.9"),
                release("v3.0.0"),
                release("v2.9.0")
            ]))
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
        assert!(newest(json!([draft, missing])).is_err());
        assert!(newest(json!({"message":"offline"})).is_err());
    }
    #[test]
    #[ignore = "Read-only public GitHub release check"]
    fn github() {
        fetch(&network::client().unwrap()).unwrap();
    }
}
