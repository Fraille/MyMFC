//! Official public notices only. No feed HTML or URLs reach the desktop.
use super::{Event, Rig, Store, desktop};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    io::Read,
    sync::{Arc, atomic::Ordering},
    thread,
    time::{Duration, Instant},
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

const URL: &str = "https://mf.life/alerts/feed.xml";
const LIMIT: u64 = 512 * 1024;
const DAY: i64 = 86400;

#[derive(Deserialize)]
struct Feed {
    #[serde(rename = "@xmlns")]
    namespace: String,
    id: String,
    entry: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    id: String,
    title: String,
    updated: String,
    summary: String,
}

#[derive(Clone, Default, Serialize)]
pub(crate) struct Status {
    checked: Option<i64>,
    failed: bool,
    latest: Vec<String>,
    delivery_failed: bool,
}

struct Notice {
    id: String,
    title: String,
    timestamp: i64,
    urgent: bool,
}

fn parse(xml: &str, now: i64) -> Result<Vec<Notice>> {
    ensure!(
        xml.len() as u64 <= LIMIT && !xml.contains("<!DOCTYPE"),
        "Invalid feed"
    );
    let feed: Feed = quick_xml::de::from_str(xml)?;
    ensure!(
        feed.namespace == "http://www.w3.org/2005/Atom"
            && feed.id == "https://mf.life/alerts/"
            && feed.entry.len() <= 512,
        "Unexpected Atom source"
    );
    let mut notices = Vec::new();
    for e in feed.entry {
        let category = e
            .summary
            .split('·')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_uppercase();
        if !["MAIN NET ", "MAINNET ", "NETWORK "]
            .iter()
            .any(|prefix| category.starts_with(prefix))
        {
            continue;
        }
        let Some(id) = e.id.strip_prefix("https://mf.life/alerts/#") else {
            continue;
        };
        if id.is_empty()
            || id.len() > 160
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        {
            continue;
        }
        let Ok(date) = OffsetDateTime::parse(&e.updated, &Rfc3339) else {
            continue;
        };
        let timestamp = date.unix_timestamp();
        if !(now - 30 * DAY..=now + 300).contains(&timestamp) {
            continue;
        }
        let summary = e.summary.to_ascii_uppercase();
        let urgent = summary.contains("ACTION REQUIRED")
            && !["NO ACTION REQUIRED", "RESOLVED", "COMPLETED"]
                .iter()
                .any(|word| summary.contains(word));
        let title = e.title.split_whitespace().collect::<Vec<_>>().join(" ");
        if title.is_empty()
            || title.len() > 512
            || title.contains(['<', '>'])
            || title
                .chars()
                .any(|c| matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        {
            continue;
        }
        notices.push(Notice {
            id: id.to_owned(),
            title: format!("{} · {}", date.date(), title),
            timestamp,
            urgent,
        });
    }
    notices.sort_by_key(|n| std::cmp::Reverse((n.urgent, n.timestamp)));
    Ok(notices)
}

fn fetch(rig: &Rig) -> Result<Vec<Notice>> {
    let response = rig
        .http
        .get(URL)
        .header("Accept", "application/atom+xml")
        .send()?;
    ensure!(
        response.status() == reqwest::StatusCode::OK
            && response.content_length().is_none_or(|n| n <= LIMIT),
        "Feed unavailable"
    );
    let mut body = String::new();
    response.take(LIMIT + 1).read_to_string(&mut body)?;
    parse(&body, crate::storage::now())
}

// Keep a per-entry revision so reordered entries and restarts cannot replay alerts.
// One notification per batch; an action request takes priority over routine updates.
fn pending(db: &Store, items: &[Notice], now: i64) -> Result<Option<bool>> {
    let initialized: bool = db.0.query_row(
        "SELECT EXISTS(SELECT 1 FROM network_notices WHERE id='')",
        [],
        |r| r.get(0),
    )?;
    for n in items {
        if !n.urgent && (!initialized || n.timestamp < now - 7 * DAY) {
            continue;
        }
        let seen: bool = db.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM network_notices WHERE id=?1 AND updated>=?2)",
            rusqlite::params![n.id, n.timestamp],
            |r| r.get(0),
        )?;
        if !seen {
            return Ok(Some(n.urgent));
        }
    }
    Ok(None)
}

fn record(db: &mut Store, items: &[Notice], now: i64) -> Result<()> {
    let tx = db.0.transaction()?;
    tx.execute(
        "DELETE FROM network_notices WHERE updated<?1",
        [now - 30 * DAY],
    )?;
    for (id, ts) in items
        .iter()
        .map(|n| (n.id.as_str(), n.timestamp))
        .chain([("", now)])
    {
        tx.execute("INSERT INTO network_notices VALUES (?1,?2) ON CONFLICT(id) DO UPDATE SET updated=max(updated,excluded.updated)",rusqlite::params![id,ts])?;
    }
    tx.commit()?;
    Ok(())
}

fn poll(rig: &Rig) -> Result<()> {
    let items = fetch(rig)?;
    let now = crate::storage::now();
    let prefs = rig.alerts.prefs();
    if !prefs.network || rig.exiting.load(Ordering::Acquire) {
        return Ok(());
    }
    let next = pending(&rig.store.lock().unwrap(), &items, now)?;
    let mut failed = false;
    if let Some(urgent) = next
        && let Some((title, body)) = Event::Network(urgent).message(prefs, true)
    {
        // Default-on alerts can arrive before the user visits Settings.
        #[cfg(target_os = "macos")]
        let allowed = desktop::authorize().is_ok();
        #[cfg(not(target_os = "macos"))]
        let allowed = true;
        failed = !allowed || !rig.alerts.prefs().network || desktop::show(title, &body).is_err();
    }
    if !failed {
        record(&mut rig.store.lock().unwrap(), &items, now)?;
    }
    *rig.alerts.network_status.lock().unwrap() = Status {
        checked: Some(now),
        failed: false,
        latest: items.iter().take(3).map(|n| n.title.clone()).collect(),
        delivery_failed: failed,
    };
    Ok(())
}

pub(super) fn start(rig: Arc<Rig>) {
    thread::spawn(move || {
        let mut due = Instant::now();
        while !rig.exiting.load(Ordering::Acquire) {
            if !rig.alerts.prefs().network {
                due = Instant::now();
            } else if Instant::now() >= due {
                if poll(&rig).is_err() {
                    rig.alerts.network_status.lock().unwrap().failed = true;
                }
                due = Instant::now() + Duration::from_secs(15 * 60);
            }
            thread::sleep(Duration::from_secs(2));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(summary: &str) -> String {
        format!(
            r#"<feed xmlns="http://www.w3.org/2005/Atom"><id>https://mf.life/alerts/</id>
        <entry><id>https://mf.life/alerts/#test-1</id><title>Upgrade &amp; restart</title>
        <updated>2027-01-01T00:00:00.000Z</updated><summary>{summary}</summary>
        <content type="html">&lt;a href="https://example.org"&gt;ignored&lt;/a&gt;</content></entry></feed>"#
        )
    }
    const NOW: i64 = 1798761600;
    #[test]
    fn filters_categories_and_unsafe_input() {
        for other in [
            "WALLET NOTICE",
            "NEW",
            "TESTNET 2 NOTICE",
            "TREASURY NOTICE",
        ] {
            assert!(parse(&feed(other), NOW).unwrap().is_empty());
        }
        let xml = feed("MAIN NET NOTICE · ACTION REQUIRED FOR NODE OPERATORS");
        let items = parse(&xml, NOW).unwrap();
        assert!(items[0].urgent);
        assert_eq!(items[0].title, "2027-01-01 · Upgrade & restart");
        assert!(parse(&xml, NOW + 31 * DAY).unwrap().is_empty());
        assert!(parse(&xml.replace("mf.life", "example.org"), NOW).is_err());
        assert!(parse(&format!("<!DOCTYPE feed>{xml}"), NOW).is_err());
        assert!(parse(&"x".repeat(LIMIT as usize + 1), NOW).is_err());
        assert!(!parse(&feed("NETWORK NOTICE · NO ACTION REQUIRED"), NOW).unwrap()[0].urgent);
    }

    #[test]
    fn bootstrap_and_revision_tracking() {
        let mut db = Store::open(std::path::Path::new(":memory:")).unwrap();
        let mut notices = parse(&feed("MAIN NET UPGRADE · COMPLETED"), NOW).unwrap();
        assert_eq!(pending(&db, &notices, NOW).unwrap(), None);
        notices[0].urgent = true;
        assert_eq!(pending(&db, &notices, NOW).unwrap(), Some(true));
        record(&mut db, &notices, NOW).unwrap();
        assert_eq!(pending(&db, &notices, NOW + 900).unwrap(), None);
        notices[0].urgent = false;
        notices[0].timestamp += 1;
        assert_eq!(pending(&db, &notices, NOW + 900).unwrap(), Some(false));
        record(&mut db, &notices, NOW + 900).unwrap();
        assert_eq!(pending(&db, &notices, NOW + 901).unwrap(), None);
    }
    #[test]
    #[ignore = "Supply a local snapshot of the public Atom feed"]
    fn local_snapshot() {
        let xml = std::fs::read_to_string(std::env::var("MYMFC_ATOM_FIXTURE").unwrap()).unwrap();
        let rows = parse(&xml, crate::storage::now()).unwrap();
        println!(
            "{} Mainnet entries, {} action requests",
            rows.len(),
            rows.iter().filter(|n| n.urgent).count()
        );
    }
}
