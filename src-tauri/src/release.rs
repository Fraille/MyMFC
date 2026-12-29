//! Release metadata and canonical version ordering shared by desktop targets.
use serde::Deserialize;

#[derive(Deserialize)]
pub(crate) struct Release {
    pub tag_name: String,
    pub draft: bool,
    pub prerelease: bool,
    pub assets: Vec<Asset>,
}
#[derive(Deserialize)]
pub(crate) struct Asset {
    pub name: String,
    pub state: String,
    pub size: u64,
}

// Only accept this project's vX.Y.Z and vX.Y.Z-dev.N formats.
// A stable build sorts after all previews of the same version.
pub(crate) fn key(tag: &str) -> Option<([u32; 3], u64)> {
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
