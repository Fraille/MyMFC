//! Release metadata and canonical version ordering shared by desktop targets.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::io::Read;

pub const LIMIT: u64 = 128 * 1024 * 1024;
pub const SIG_LIMIT: u64 = 4096;

#[derive(Debug, Serialize, PartialEq)]
pub struct Available {
    pub tag: String,
    pub notes: String,
}

#[derive(Deserialize)]
pub(crate) struct Release {
    pub tag_name: String,
    pub draft: bool,
    pub prerelease: bool,
    pub body: Option<String>,
    pub assets: Vec<Asset>,
}
#[derive(Deserialize)]
pub(crate) struct Asset {
    pub name: String,
    pub state: String,
    pub size: u64,
}

// Only accept this project's vX.Y.Z, vX.Y.Z-rc.N and vX.Y.Z-dev.N formats.
// A stable build sorts after all previews of the same version.
pub(crate) fn key(tag: &str) -> Option<([u32; 3], u64)> {
    fn number(s: &str) -> Option<u32> {
        let n = s.parse::<u32>().ok()?;
        (s == n.to_string()).then_some(n)
    }
    let tag = tag.strip_prefix('v')?;
    let (base, rank) = match tag.split_once("-dev.") {
        Some((base, n)) => (base, u64::from(number(n)?)),
        None => match tag.split_once("-rc.") {
            Some((base, n)) => (base, (1u64 << 32) + u64::from(number(n)?)),
            None => (tag, u64::MAX),
        },
    };
    let mut parts = base.split('.');
    let version = [
        number(parts.next()?)?,
        number(parts.next()?)?,
        number(parts.next()?)?,
    ];
    parts.next().is_none().then_some((version, rank))
}

#[derive(Clone, Copy)]
pub struct PackageFormat {
    pub suffix: &'static str,
    pub manifest: bool,
}

pub fn newest(
    data: serde_json::Value,
    preview: bool,
    current: &str,
    format: PackageFormat,
) -> Result<Option<Available>> {
    let installed = key(current).context("Invalid installed version")?;
    let releases: Vec<Release> = serde_json::from_value(data)?;
    let mut best = None;
    for r in releases {
        let Some(rank) = key(&r.tag_name) else {
            continue;
        };
        if r.draft
            || (!preview && r.prerelease)
            || r.prerelease != (rank.1 != u64::MAX)
            || rank <= installed
            || best.as_ref().is_some_and(|(k, _)| *k >= rank)
        {
            continue;
        }
        let file = format!("MyMFC_{}_{}", &r.tag_name[1..], format.suffix);
        let has = |name: &str, limit| {
            r.assets
                .iter()
                .any(|a| a.name == name && a.state == "uploaded" && (1..=limit).contains(&a.size))
        };
        let proof = if format.manifest {
            has("latest.json", 4_000_000)
        } else {
            has(&format!("{file}.sig"), SIG_LIMIT)
        };
        if has(&file, LIMIT) && proof {
            best = Some((
                rank,
                Available {
                    tag: r.tag_name,
                    notes: r.body.unwrap_or_default().chars().take(3000).collect(),
                },
            ));
        }
    }
    Ok(best.map(|(_, item)| item))
}

pub fn discover(
    http: &reqwest::blocking::Client,
    preview: bool,
    current: &str,
    format: PackageFormat,
) -> Result<Option<Available>> {
    let response = http
        .get("https://api.github.com/repos/Fraille/MyMFC/releases?per_page=30")
        .header("User-Agent", "MyMFC")
        .header("Accept", "application/vnd.github+json")
        .send()?;
    ensure!(response.status().is_success(), "GitHub unavailable");
    newest(crate::network::read(response)?, preview, current, format)
}

pub fn download_error(error: anyhow::Error) -> String {
    if error.is::<reqwest::Error>() || error.is::<std::io::Error>() {
        "Download interrupted. Check your connection and retry.".into()
    } else {
        "Download or signature verification failed. No update installed.".into()
    }
}

pub type Progress = tauri::ipc::Channel<(u64, Option<u64>)>;

pub fn receive(
    mut input: impl Read,
    total: Option<u64>,
    progress: Option<&Progress>,
) -> Result<Vec<u8>> {
    ensure!(
        total.is_none_or(|n| (1..=LIMIT).contains(&n)),
        "Invalid package size"
    );
    let mut data = Vec::new();
    let mut chunk = [0; 65536];
    let mut reported = 0;
    loop {
        let n = input.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        ensure!(data.len() + n <= LIMIT as usize, "Oversized package");
        data.extend_from_slice(&chunk[..n]);
        let size = data.len() as u64;
        if size - reported >= 262144 || Some(size) == total {
            if let Some(channel) = progress {
                let _ = channel.send((size, total));
            }
            reported = size;
        }
    }
    ensure!(
        !data.is_empty() && total.is_none_or(|n| n == data.len() as u64),
        "Incomplete package"
    );
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn canonical_order_and_signed_channels() {
        assert!(key("v1.0.0-dev.4294967295") < key("v1.0.0-rc.1"));
        assert!(key("v1.0.0-rc.10") > key("v1.0.0-rc.2"));
        assert!(key("v1.0.0-rc.10") < key("v1.0.0"));
        for bad in [
            "v1.0.0-rc.01",
            "v1.0.0-rc.",
            "v1.0.0-rc.1-dev.1",
            "v1.0.0-rc.1/",
        ] {
            assert!(key(bad).is_none());
        }
        for (suffix, manifest) in [
            ("fixture-setup", true),
            ("amd64.deb", false),
            ("aarch64.dmg", false),
        ] {
            let format = PackageFormat { suffix, manifest };
            let file = format!("MyMFC_1.0.0-rc.1_{suffix}");
            let proof = if format.manifest {
                "latest.json".to_string()
            } else {
                format!("{file}.sig")
            };
            let mut data = json!([{"tag_name":"v1.0.0-rc.1","body":"Changes","draft":false,"prerelease":true,"assets":[
                {"name":file,"size":15,"state":"uploaded"},{"name":proof,"size":50,"state":"uploaded"}]}]);
            let check = |data, preview| newest(data, preview, "v1.0.0-dev.9", format).unwrap();
            assert_eq!(check(data.clone(), true).unwrap().notes, "Changes");
            assert!(check(data.clone(), false).is_none());
            data[0]["assets"][1]["state"] = json!("new");
            assert!(check(data, true).is_none());
        }
    }

    #[test]
    fn partial_downloads_are_rejected() {
        assert!(receive(&b"abc"[..], Some(4), None).is_err());
        assert!(receive(&b"abc"[..], Some(LIMIT + 1), None).is_err());
        assert!(receive(&b""[..], None, None).is_err());
        assert_eq!(receive(&b"abc"[..], None, None).unwrap(), b"abc");
    }
}
