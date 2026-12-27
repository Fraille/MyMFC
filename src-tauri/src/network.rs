use anyhow::{Context, Result, bail, ensure};
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{io::Read, time::Duration};

pub const GENESIS: &str = "0x1a468127d7396489006914e0b82cbf7638f0447b044b41e0b64a456e1be2be7e";
const MAINNET: &str = "MFCoin 2.0 Mainnet MFC20";

pub fn account(address: &str) -> Result<String> {
    ensure!(
        address.len() == 64 && address.starts_with("mfcx1"),
        "Enter a Mainnet mfcx address."
    );
    let (prefix, data) = bech32::decode(address).context("Invalid address checksum.")?;
    ensure!(
        data.len() == 33
            && data[0] == 0
            && bech32::encode::<bech32::Bech32m>(prefix, &data)? == address,
        "Invalid Mainnet address format."
    );
    Ok(format!("0x{}", hex::encode(&data[1..])))
}

pub fn client() -> Result<Client> {
    Ok(Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(8))
        .build()?)
}
pub fn read(response: reqwest::blocking::Response) -> Result<Value> {
    let mut bytes = Vec::new();
    response
        .error_for_status()?
        .take(4_000_001)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 4_000_000, "Oversize response");
    Ok(serde_json::from_slice(&bytes)?)
}
pub(crate) fn get(http: &Client, path: &str) -> Result<Value> {
    let timeout = if path.contains("analytics") { 30 } else { 8 };
    read(
        http.get(format!("https://mf.life/api/{path}"))
            .timeout(Duration::from_secs(timeout))
            .send()?,
    )
}
pub(crate) fn amount(v: &Value) -> Result<u128> {
    let s = v.as_str().context("Missing MFC amount")?;
    ensure!(s.bytes().all(|b| b.is_ascii_digit()), "Invalid base units");
    Ok(s.parse()?)
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    chain: String,
    pub best_block: u64,
    finalized_block: u64,
    finality_lag: u64,
    validator_count: u32,
    public_node_peers: Vec<u32>,
    pub status: String,
    observed_at: String,
    rewards: Rewards,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rewards {
    pow_paid: String,
    treasury_paid: String,
}
fn status(raw: Value) -> Result<Status> {
    let s: Status = serde_json::from_value(raw)?;
    ensure!(
        s.chain == MAINNET && s.best_block >= s.finalized_block,
        "Unexpected network or heights"
    );
    s.rewards.pow_paid.parse::<u128>()?;
    s.rewards.treasury_paid.parse::<u128>()?;
    Ok(s)
}
pub fn head(http: &Client) -> Result<u64> {
    let s = status(get(http, "mainnet/network-status")?)?;
    ensure!(
        s.status == "synced" && s.best_block > 0,
        "No synced Mainnet reference"
    );
    Ok(s.best_block)
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Race {
    miner_count: u32,
    blocks: u32,
    start_block: u64,
    end_block: u64,
    average_block_time: f64,
    difficulty: String,
    network_hashrate: u64,
    miners: Vec<Winner>,
    observed_at: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Winner {
    address: String,
    blocks: u32,
    share: f64,
    estimated_hashrate: u64,
    balance: String,
}
#[derive(Deserialize, Serialize)]
struct Point {
    at: String,
    difficulty: String,
    hashrate: u64,
}
#[derive(Deserialize, Serialize)]
struct Block {
    number: u64,
    hash: String,
    timestamp: String,
    status: String,
}

pub fn fetch(http: &Client, topic: &str, address: &str) -> Result<Value> {
    match topic {
        "status" => Ok(json!(status(get(http, "mainnet/network-status")?)?)),
        "race" => {
            let r: Race = serde_json::from_value(get(http, "mainnet/mining-race?blocks=2000")?)?;
            r.difficulty.parse::<u128>()?;
            for m in &r.miners {
                account(&m.address)?;
                m.balance.parse::<u128>()?;
                ensure!((0.0..=100.).contains(&m.share), "Invalid block share");
            }
            Ok(json!(r))
        }
        "blocks" => {
            let mut data = get(http, "mainnet-explorer/blocks?limit=30")?;
            let b: Vec<Block> = serde_json::from_value(data["blocks"].take())?;
            Ok(json!(
                b.into_iter()
                    .filter(|v| v.status == "finalized")
                    .collect::<Vec<_>>()
            ))
        }
        "supply" => {
            let s = get(http, "mainnet/supply")?;
            ensure!(
                s["network"] == "mainnet"
                    && s["currency"] == "MFC"
                    && s["decimals"] == 12
                    && s["block"]["finalized"] == true,
                "Unexpected supply"
            );
            let p = &s["planck"];
            ensure!(
                amount(&p["totalSupply"])? >= amount(&p["circulatingSupply"])?,
                "Invalid supply"
            );
            Ok(p.clone())
        }
        "7" | "30" | "90" => {
            let mut a = get(http, &format!("mainnet-explorer/analytics?days={topic}"))?;
            ensure!(
                a["range"]["days"] == topic.parse::<u32>()?,
                "Different analytics period"
            );
            let points: Vec<Point> = serde_json::from_value(a["hashrateHistory"].take())?;
            for p in &points {
                p.difficulty.parse::<u128>()?;
            }
            Ok(json!(points))
        }
        "account" => {
            let id = account(address)?;
            let a = get(
                http,
                &format!("mainnet-explorer/accounts/{address}?limit=30"),
            )?;
            let wallet = &a["account"];
            ensure!(
                wallet["address"] == address && wallet["accountId"] == id,
                "Wrong payout account"
            );
            let balance = amount(&wallet["free"])?
                .checked_add(amount(&wallet["reserved"])?)
                .context("Balance overflow")?;
            let mut deposits = vec![];
            for e in a["balanceEvents"].as_array().context("Missing events")? {
                if e["status"] == "finalized"
                    && e["kind"] == "deposit"
                    && e["asset"] == "MFC"
                    && e["toAddress"] == address
                    && e["extrinsicIndex"] == Value::Null
                {
                    deposits.push(json!({"hash":e["blockHash"].as_str().context("Missing block hash")?,"block":e["blockNumber"].as_u64().context("Missing height")?,"time":e["timestamp"].as_str().context("Missing time")?,"amount":amount(&e["amount"])?.to_string()}));
                }
            }
            Ok(json!({"address":address,"balance":balance.to_string(),"deposits":deposits}))
        }
        _ => bail!("Unsupported data source"),
    }
}
// First-year schedule only. Never infer attribution from a credit amount alone.
const POW: &str = "856164383561";
const TREASURY: &str = "0x00b50243647e8bbb0b9a1517b2193748884ed9b15fcbfdb5dc69110f34af3c2d";
fn pair_matches(data: &Value, credit: &Value, address: &str) -> bool {
    let block = &data["block"];
    let Some(height) = credit["block"].as_u64() else {
        return false;
    };
    if !(10..5_256_000).contains(&height)
        || block["number"] != height
        || block["hash"] != credit["hash"]
        || block["status"] != "finalized"
    {
        return false;
    }
    let Some(events) = data["balanceEvents"].as_array() else {
        return false;
    };
    let valid = |event: &Value| {
        event["blockHash"] == block["hash"]
            && event["blockNumber"] == height
            && event["status"] == "finalized"
            && event["kind"] == "deposit"
            && event["asset"] == "MFC"
            && event.get("extrinsicIndex") == Some(&Value::Null)
    };
    events.windows(2).any(|p| {
        valid(&p[0])
            && valid(&p[1])
            && p[0]["toAddress"] == address
            && p[0]["amount"] == POW
            && p[0]["amount"] == credit["amount"]
            && p[1]["toAccount"] == TREASURY
            && p[1]["amount"] == "380517503806"
    })
}
pub fn match_rewards(rig: &crate::Rig, address: &str, wallet: &mut Value) -> Result<()> {
    let mut checked = 0;
    let mut incomplete = false;
    for credit in wallet["deposits"].as_array().context("Missing deposits")? {
        if credit["amount"] != POW {
            continue;
        }
        let height = credit["block"].as_i64().context("Missing block")?;
        if rig.store.lock().unwrap().known(address, height)? {
            continue;
        }
        if checked >= 3 {
            incomplete = true;
            break;
        }
        checked += 1;
        match get(&rig.http, &format!("mainnet-explorer/blocks/{height}")) {
            Ok(block) if pair_matches(&block, credit, address) => {
                rig.store.lock().unwrap().record(
                    address,
                    height,
                    POW,
                    credit["time"].as_str().context("Missing timestamp")?,
                )?;
            }
            _ => incomplete = true,
        }
    }
    wallet["rewards"] = rig.store.lock().unwrap().rewards(address)?;
    wallet["pending"] = json!(incomplete);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finalized_pair_only() {
        let credit = json!({"block":398222,"hash":"abc","amount":POW});
        let event = json!({"blockNumber":398222,"blockHash":"abc","status":"finalized","kind":"deposit","asset":"MFC","extrinsicIndex":null,"toAddress":"a","amount":POW});
        let mut treasury = event.clone();
        treasury["toAccount"] = json!(TREASURY);
        treasury["amount"] = json!("380517503806");
        let mut block = json!({"block":{"number":398222,"hash":"abc","status":"finalized"},"balanceEvents":[event,treasury]});
        assert!(pair_matches(&block, &credit, "a"));
        assert!(!pair_matches(&block, &credit, "b"));
        block["balanceEvents"][1]["amount"] = json!("1");
        assert!(!pair_matches(&block, &credit, "a"));
    }
    #[test]
    fn mainnet_vectors() {
        let a = "mfcx1qr0q6mcy33zau35pvz8qnt87z02mzmrp04ehd7n0d4m67rg8c4axwm22jed";
        assert_eq!(
            account(a).unwrap(),
            "0xde0d6f048c45de4681608e09acfe13d5b16c617d7376fa6f6d77af0d07c57a67"
        );
        for invalid in [
            a.to_uppercase(),
            a.replace("jed", "jeq"),
            "tmfcx1qr0q6mcy33zau35pvz8qnt87z02mzmrp04ehd7n0d4m67rg8c4axwyt737x".into(),
        ] {
            assert!(account(&invalid).is_err())
        }
    }
    #[test]
    fn http_error_is_rejected() {
        use std::{io::Write, net::TcpListener};
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", server.local_addr().unwrap());
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = server.accept().unwrap();
            let mut buf = [0u8; 512];
            let _ = stream.read(&mut buf);
            stream
                .write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 2\r\n\r\n{}")
                .unwrap()
        });
        assert!(read(client().unwrap().get(url).send().unwrap()).is_err());
        handle.join().unwrap();
    }
    #[test]
    fn rejects_wrong_chain_and_invalid_data() {
        assert!(status(json!({"chain":"testnet"})).is_err());
        assert!(amount(&json!("0.1")).is_err());
        assert!(amount(&json!(0.1)).is_err());
        assert_eq!(
            amount(&json!("99999999999999999999")).unwrap(),
            99999999999999999999
        );
        assert!(fetch(&client().unwrap(), "https://example.com", "").is_err());
    }
    #[test]
    #[ignore = "Read-only public Mainnet smoke check"]
    fn public_api() {
        let c = client().unwrap();
        let data = get(&c, "mainnet-explorer/blocks/398222").unwrap();
        let credit = json!({"block":398222,"hash":"0xc9ee3ebb22decb9cb31576bba8ce6a4a19a755ffe09d4efec0658d301097cb28","amount":POW});
        assert!(pair_matches(
            &data,
            &credit,
            "mfcx1qrvp8mw58j3xeaupaxueed74uzqdpa90qnqzjfanl3ht0ltq2dfx2hf4vcr"
        ));
        for topic in [
            "status", "race", "supply", "blocks", "7", "30", "90", "account",
        ] {
            fetch(
                &c,
                topic,
                "mfcx1qrvp8mw58j3xeaupaxueed74uzqdpa90qnqzjfanl3ht0ltq2dfx2hf4vcr",
            )
            .unwrap_or_else(|e| panic!("{topic}: {e}"));
        }
    }
}
