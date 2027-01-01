//! Watch-only Mainnet accounts. No secret input, signing or transfers.
use crate::{App, network, storage::Store};
use anyhow::{Context, Result, ensure};
use qrcode::{Color, QrCode};
use serde_json::{Value, json};

impl Store {
    pub(crate) fn watch_list(&self, action: &str, address: &str) -> Result<Vec<String>> {
        if action != "list" {
            network::account(address)?;
            match action {
                "add" => {
                    self.0.execute(
                        "INSERT OR IGNORE INTO wallet_watch(address) VALUES(?1)",
                        [address],
                    )?;
                }
                "remove" => {
                    self.0
                        .execute("DELETE FROM wallet_watch WHERE address=?1", [address])?;
                }
                _ => anyhow::bail!("Invalid action"),
            }
        }
        let mut q = self
            .0
            .prepare("SELECT address FROM wallet_watch ORDER BY rowid")?;
        let items = q
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(items
            .into_iter()
            .filter(|a| network::account(a).is_ok())
            .collect())
    }
}
#[tauri::command]
pub fn watch_accounts(rig: App, action: String, address: String) -> Result<Vec<String>, String> {
    rig.store
        .lock()
        .unwrap()
        .watch_list(&action, &address)
        .map_err(|_| "Could not update the list. Use a valid public Mainnet mfcx address.".into())
}
#[tauri::command]
pub fn receive_qr(address: String) -> Result<Vec<String>, String> {
    network::account(&address).map_err(|_| "Invalid Mainnet address")?;
    let qr = QrCode::new(address.as_bytes()).map_err(|_| "Address encoding failed")?;
    Ok(qr
        .to_colors()
        .chunks(qr.width())
        .map(|row| {
            row.iter()
                .map(|c| if *c == Color::Dark { '1' } else { '0' })
                .collect()
        })
        .collect())
}

pub(crate) fn summary(raw: &Value, address: &str) -> Result<Value> {
    let id = network::account(address)?;
    let a = &raw["account"];
    ensure!(
        a["address"] == address && a["accountId"] == id,
        "Wrong account"
    );
    let free = network::amount(&a["free"])?;
    let reserved = network::amount(&a["reserved"])?;
    let total = free.checked_add(reserved).context("Balance overflow")?;
    let available = network::amount(&a["spendable"])?;
    ensure!(available <= free, "Invalid spendable amount");
    let mut events = Vec::new();
    for e in raw["balanceEvents"]
        .as_array()
        .context("Missing activity")?
        .iter()
        .take(30)
    {
        if e["asset"] != "MFC" {
            continue;
        }
        let from = e["fromAddress"] == address;
        let to = e["toAddress"] == address;
        if !from && !to {
            continue;
        }
        let direction = match (from, to) {
            (true, true) => "Self",
            (true, false) => "Out",
            _ => "In",
        };
        let amount = network::amount(&e["amount"])?;
        let block = e["blockNumber"].as_u64().context("Missing block")?;
        let kind = e["kind"].as_str().context("Missing type")?;
        let status = e["status"].as_str().context("Missing status")?;
        let time = e["timestamp"].as_str().context("Missing timestamp")?;
        let counterparty = match direction {
            "In" => e["fromAddress"].as_str(),
            "Out" => e["toAddress"].as_str(),
            _ => None,
        }
        .filter(|address| network::account(address).is_ok());
        events.push(json!({"counterparty":counterparty,"block":block,"time":time,"amount":amount.to_string(),"kind":kind,"status":status,"direction":direction}));
    }
    Ok(
        json!({"address":address,"total":total.to_string(),"reserved":reserved.to_string(),"available":available.to_string(),"events":events}),
    )
}
#[tauri::command]
pub async fn wallet_activity(rig: App<'_>, topic: String) -> Result<Value, String> {
    network::account(&topic).map_err(|_| "Invalid Mainnet address")?;
    let state = rig.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        network::get(
            &state.http,
            &format!("mainnet-explorer/accounts/{topic}?limit=30"),
        )
        .and_then(|raw| summary(&raw, &topic))
        .map_err(|_| "Account unavailable. Retrying…".to_string())
    })
    .await
    .map_err(|_| "Account request interrupted".to_string())?
}
#[cfg(test)]
mod tests {
    use super::*;
    const ADDR: &str = "mfcx1qr0q6mcy33zau35pvz8qnt87z02mzmrp04ehd7n0d4m67rg8c4axwm22jed";
    #[test]
    fn watch_only_never_changes_payout() {
        let db = Store::open(std::path::Path::new(":memory:")).unwrap();
        let before = db.config().unwrap();
        for bad in ["private material", "tmfcx1", "mfcx1invalid"] {
            assert!(db.watch_list("add", bad).is_err());
            assert!(receive_qr(bad.to_string()).is_err());
        }
        for _ in 0..2 {
            assert_eq!(db.watch_list("add", ADDR).unwrap(), [ADDR]);
        }
        assert!(db.watch_list("remove", ADDR).unwrap().is_empty());
        assert!(db.config().unwrap() == before);
        let qr = receive_qr(ADDR.to_string()).unwrap();
        assert_eq!(
            qr,
            include_str!("../../tests/wallet-qr.txt")
                .lines()
                .collect::<Vec<_>>()
        );
        assert!(qr.len() >= 21 && qr.iter().all(|row| row.len() == qr.len()));
    }
    #[test]
    fn validates_account_and_preserves_base_units() {
        let mut raw = json!({"account":{"address":ADDR,"accountId":network::account(ADDR).unwrap(),"free":"99999999999999999999","reserved":"1","spendable":"0"},"balanceEvents":[]});
        for (from, to) in [("", ADDR), (ADDR, ""), (ADDR, ADDR), ("", "")] {
            raw["balanceEvents"].as_array_mut().unwrap().push(json!({"fromAddress":from,"toAddress":to,"blockNumber":7,"timestamp":"2026-12-25T00:00:00Z","status":"finalized","asset":"MFC","kind":"transfer","amount":"1"}));
        }
        let result = summary(&raw, ADDR).unwrap();
        assert_eq!(result["total"], "100000000000000000000");
        assert_eq!(result["events"].as_array().unwrap().len(), 3);
        for (i, d) in ["In", "Out", "Self"].iter().enumerate() {
            assert_eq!(result["events"][i]["direction"], *d);
        }
        raw["account"]["accountId"] = json!("wrong");
        assert!(summary(&raw, ADDR).is_err());
        raw["account"]["accountId"] = json!(network::account(ADDR).unwrap());
        raw["account"]["free"] = json!(u128::MAX.to_string());
        assert!(summary(&raw, ADDR).is_err());
    }
}
