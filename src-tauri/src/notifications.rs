//! Only typed events can reach the desktop. No wallet IDs, keys, logs or raw network strings.
mod atom;
use crate::{App, Rig, Store, network, transfer, vault, wallet};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Preferences {
    incoming: bool,
    finalized: bool,
    failed: bool,
    block: bool,
    stop: bool,
    disconnected: bool,
    #[serde(default = "Preferences::network_default")]
    network: bool,
    hide_amounts: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            incoming: false,
            finalized: false,
            failed: false,
            block: false,
            stop: false,
            disconnected: false,
            network: Self::network_default(),
            hide_amounts: true,
        }
    }
}
impl Preferences {
    fn network_default() -> bool {
        true
    }
    fn load(db: &Store) -> Self {
        db.0.query_row("SELECT settings FROM notifications WHERE id=1", [], |r| {
            r.get::<_, String>(0)
        })
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
    }
    fn save(self, db: &Store) -> Result<()> {
        db.0.execute(
            "INSERT OR REPLACE INTO notifications VALUES(1,?1)",
            [serde_json::to_string(&self)?],
        )?;
        Ok(())
    }
}
pub enum Event {
    Update,
    Network(bool),
    Incoming(u128),
    Finalized(u128),
    Failed,
    Expired,
    Block(Option<u64>),
    Stop,
    Disconnected,
}
impl Event {
    fn message(&self, p: Preferences, privacy: bool) -> Option<(&'static str, String)> {
        let amount = |n: u128, fallback: &str| {
            if p.hide_amounts || privacy {
                return fallback.to_owned();
            }
            let unit = 1_000_000_000_000u128;
            let number = format!("{}.{:012}", n / unit, n % unit);
            format!("{} MFC", number.trim_end_matches('0').trim_end_matches('.'))
        };
        Some(match self {
            Self::Network(required) if p.network => (
                if *required {
                    "MFCoin Mainnet · Action required"
                } else {
                    "MFCoin network update"
                },
                "See Settings → Notifications in MyMFC for the official notice.".into(),
            ),
            Self::Update => (
                "MyMFC update available",
                "Open Settings to review the new version.".into(),
            ),
            Self::Incoming(n) if p.incoming => (
                "MFC received",
                amount(*n, "An incoming payment was finalized."),
            ),
            Self::Finalized(n) if p.finalized => (
                "Transfer finalized",
                amount(*n, "Your outgoing transfer was confirmed."),
            ),
            Self::Failed if p.failed => {
                ("Transfer failed", "Check the receipt in My wallet.".into())
            }
            Self::Expired if p.failed => (
                "Transfer expired",
                "Check the receipt before trying again.".into(),
            ),
            Self::Block(h) if p.block => (
                "Block found",
                h.map_or_else(
                    || "Reported by the local node.".into(),
                    |n| format!("Local block #{n}. Reward not yet verified."),
                ),
            ),
            Self::Stop if p.stop => (
                "Mining stopped",
                "Emergency stop, safety limit or session error. Check Logs.".into(),
            ),
            Self::Disconnected if p.disconnected => (
                "Node connection lost",
                "Local RPC or peer connectivity was lost.".into(),
            ),
            _ => return None,
        })
    }
}
pub struct Alerts {
    pub(crate) network_status: Mutex<atom::Status>,
    settings: Arc<Mutex<Preferences>>,
    privacy: Arc<AtomicBool>,
    queue: mpsc::SyncSender<(Event, bool)>,
}
impl Alerts {
    pub fn new(db: &Store) -> Self {
        let (queue, receiver) = mpsc::sync_channel::<(Event, bool)>(64);
        let settings = Arc::new(Mutex::new(Preferences::load(db)));
        let privacy = Arc::new(AtomicBool::new(false));
        let result = Self {
            network_status: Mutex::default(),
            settings: settings.clone(),
            privacy: privacy.clone(),
            queue,
        };
        thread::spawn(move || {
            while let Ok((event, hidden)) = receiver.recv() {
                #[cfg(target_os = "macos")]
                if desktop::authorize().is_err() {
                    continue;
                }
                let current = *settings.lock().unwrap();
                if let Some((title, body)) =
                    event.message(current, hidden || privacy.load(Ordering::Acquire))
                {
                    let _ = desktop::show(title, &body);
                }
            }
        });
        result
    }
    fn prefs(&self) -> Preferences {
        *self.settings.lock().unwrap()
    }
    pub fn emit(&self, event: Event) {
        let p = self.prefs();
        if event.message(p, true).is_some() {
            let _ = self.queue.try_send((
                event,
                p.hide_amounts || self.privacy.load(Ordering::Acquire),
            ));
        }
    }
    pub fn outgoing(&self) -> bool {
        let p = self.prefs();
        p.finalized || p.failed
    }
}
#[tauri::command]
pub fn preferences(rig: App) -> Preferences {
    rig.alerts.prefs()
}
#[tauri::command]
pub async fn save_notifications(rig: App<'_>, settings: Preferences) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let before = rig.alerts.prefs();
        if (settings.network && !before.network)
            || (settings.incoming && !before.incoming)
            || (settings.finalized && !before.finalized)
            || (settings.failed && !before.failed)
        {
            tauri::async_runtime::spawn_blocking(desktop::authorize)
                .await
                .map_err(|_| desktop::HELP)?
                .map_err(|e| e.to_string())?;
        }
    }
    let mut current = rig.alerts.settings.lock().unwrap();
    settings
        .save(&rig.store.lock().unwrap())
        .map_err(|_| "Could not save notifications.")?;
    *current = settings;
    Ok(())
}
#[tauri::command]
pub fn notification_privacy(rig: App, enabled: bool) {
    rig.alerts.privacy.store(enabled, Ordering::Release);
}
#[tauri::command]
pub async fn test_notification() -> Result<Option<bool>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        #[cfg(target_os = "macos")]
        let banners = Some(desktop::authorize().map_err(|e| e.to_string())?);
        #[cfg(not(target_os = "macos"))]
        let banners = None;
        desktop::show("MyMFC", "Test notification. No wallet data included.")
            .map_err(|_| desktop::HELP.to_string())?;
        Ok(banners)
    })
    .await
    .map_err(|_| "Notification unavailable.")?
}

#[derive(Default)]
pub struct Link {
    connected: bool,
    lost_since: Option<Instant>,
}
impl Link {
    pub fn lost(&mut self) -> bool {
        self.lost_since = None;
        std::mem::take(&mut self.connected)
    }
    pub fn update(&mut self, online: bool, now: Instant) -> bool {
        if online {
            self.connected = true;
            self.lost_since = None;
        } else if self.connected
            && now
                .duration_since(*self.lost_since.get_or_insert(now))
                .as_secs()
                >= 15
        {
            return self.lost();
        }
        false
    }
}

// A finalized block is immutable. Establish a baseline on the first successful
// observation per account, including an empty history, then aggregate each batch.
fn received(cursor: &mut Option<u64>, data: &serde_json::Value) -> Result<Option<u128>> {
    let mut high = cursor.unwrap_or(0);
    let mut total = 0u128;
    for e in data["events"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("Missing activity"))?
    {
        if e["status"] != "finalized" {
            continue;
        }
        let block = e["block"]
            .as_u64()
            .ok_or_else(|| anyhow::anyhow!("Missing block"))?;
        high = high.max(block);
        if cursor.is_some_and(|last| block > last)
            && e["direction"] == "In"
            && matches!(e["kind"].as_str(), Some("transfer" | "deposit"))
        {
            total = total
                .checked_add(network::amount(&e["amount"])?)
                .ok_or_else(|| anyhow::anyhow!("Amount overflow"))?;
        }
    }
    *cursor = Some(high);
    Ok((total > 0).then_some(total))
}
fn poll(rig: &Rig, cursors: &mut HashMap<String, Option<u64>>) -> Result<()> {
    let mut addresses: HashSet<_> = rig
        .store
        .lock()
        .unwrap()
        .watch_list("list", "")?
        .into_iter()
        .collect();
    if rig.root.join("wallet-v1.sqlite").exists() {
        addresses.extend(vault::list(&vault::open(&rig.root)?)?);
    }
    cursors.retain(|a, _| addresses.contains(a));
    for address in addresses {
        if !rig.alerts.prefs().incoming || rig.exiting.load(Ordering::Acquire) {
            break;
        }
        if let Ok(data) = network::get(
            &rig.http,
            &format!("mainnet-explorer/accounts/{address}?limit=30"),
        )
        .and_then(|raw| wallet::summary(&raw, &address))
            && let Ok(Some(n)) = received(cursors.entry(address).or_default(), &data)
        {
            rig.alerts.emit(Event::Incoming(n));
        }
    }
    Ok(())
}
pub fn start(rig: Arc<Rig>) {
    atom::start(rig.clone());
    let state = rig.clone();
    thread::spawn(move || {
        let mut cursors = HashMap::new();
        let mut last = None::<Instant>;
        while !state.exiting.load(Ordering::Acquire) {
            if !state.alerts.prefs().incoming {
                cursors.clear();
                last = None;
            } else if last.is_none_or(|t| t.elapsed().as_secs() >= 60) {
                let _ = poll(&state, &mut cursors);
                last = Some(Instant::now());
            }
            thread::sleep(Duration::from_secs(2));
        }
    });
    thread::spawn(move || {
        while !rig.exiting.load(Ordering::Acquire) {
            if rig.alerts.outgoing() && rig.root.join("wallet-v1.sqlite").exists() {
                let _ = transfer::check_pending(&rig);
            }
            thread::sleep(Duration::from_secs(15));
        }
    });
}

use crate::platform::desktop;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn upgrading_preserves_previous_opt_ins() {
        let mut old = json!(Preferences::default());
        old.as_object_mut().unwrap().remove("network");
        old["block"] = json!(true);
        let p: Preferences = serde_json::from_value(old).unwrap();
        assert!(p.block && p.network);
    }
    #[test]
    fn preferences_are_independent_and_persist() {
        let db = Store::open(std::path::Path::new(":memory:")).unwrap();
        let mut off = Preferences::load(&db);
        assert_eq!(off, Preferences::default());
        assert!(off.network);
        off.network = false;
        off.save(&db).unwrap();
        assert_eq!(Preferences::load(&db), off);
        assert!(off.hide_amounts);
        let events = [
            Event::Incoming(1),
            Event::Finalized(1),
            Event::Failed,
            Event::Block(Some(7)),
            Event::Stop,
            Event::Disconnected,
            Event::Network(true),
        ];
        for (i, key) in [
            "incoming",
            "finalized",
            "failed",
            "block",
            "stop",
            "disconnected",
            "network",
        ]
        .iter()
        .enumerate()
        {
            let mut v = json!(off);
            v[*key] = json!(true);
            let p: Preferences = serde_json::from_value(v).unwrap();
            p.save(&db).unwrap();
            assert_eq!(Preferences::load(&db), p);
            for (j, e) in events.iter().enumerate() {
                assert!(e.message(off, false).is_none());
                assert_eq!(e.message(p, false).is_some(), i == j);
            }
            assert_eq!(Event::Expired.message(p, false).is_some(), i == 2);
        }
    }
    #[test]
    fn amounts_require_opt_in_and_no_privacy_mode() {
        let mut p = Preferences {
            incoming: true,
            finalized: true,
            ..Default::default()
        };
        for event in [
            Event::Incoming(1_000_000_000_001),
            Event::Finalized(1_000_000_000_001),
        ] {
            p.hide_amounts = true;
            let hidden = event.message(p, false).unwrap().1;
            assert!(!hidden.contains('1'));
            p.hide_amounts = false;
            assert_eq!(event.message(p, true).unwrap().1, hidden);
            assert_eq!(event.message(p, false).unwrap().1, "1.000000000001 MFC");
        }
        assert_eq!(
            Event::Incoming(10_000_000_000_000)
                .message(p, false)
                .unwrap()
                .1,
            "10 MFC"
        );
    }
    #[test]
    fn baseline_pending_duplicates_and_reordered_events() {
        let mut cursor = None;
        let mut data = json!({"events":[{"block":5,"direction":"In","amount":"200","kind":"transfer","status":"finalized"},{"block":7,"direction":"In","amount":"2","kind":"transfer","status":"pending"}]});
        assert_eq!(received(&mut cursor, &data).unwrap(), None);
        data["events"][1]["status"] = json!("finalized");
        data["events"].as_array_mut().unwrap().extend([
            json!({"block":6,"direction":"In","amount":"3","kind":"deposit","status":"finalized"}),
            json!({"block":7,"direction":"Self","amount":"10","kind":"transfer","status":"finalized"}),
            json!({"block":7,"direction":"Out","amount":"20","kind":"transfer","status":"finalized"})]);
        assert_eq!(received(&mut cursor, &data).unwrap(), Some(5));
        assert_eq!(received(&mut cursor, &data).unwrap(), None);
        assert_eq!(received(&mut cursor, &json!({"events":[]})).unwrap(), None);
        assert_eq!(received(&mut cursor, &data).unwrap(), None);
    }
    #[test]
    fn disconnect_debounces_until_reconnected() {
        let mut l = Link::default();
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        assert!(!l.update(false, at(0)));
        assert!(!l.update(true, at(5)));
        assert!(!l.update(false, at(7)));
        assert!(!l.update(false, at(21)));
        assert!(l.update(false, at(22)));
        assert!(!l.update(false, at(90)));
        assert!(!l.lost());
        assert!(!l.update(true, at(95)));
        assert!(l.lost());
    }
    #[test]
    #[cfg(windows)]
    #[ignore = "shows one real Windows notification without account data"]
    fn desktop_smoke() {
        desktop::show("MyMFC", "Test notification. No wallet data included.").unwrap();
    }
}
