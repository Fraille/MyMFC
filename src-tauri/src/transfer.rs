//! Native MFC only. The webview never supplies a call, runtime, node or signing payload.
use crate::{App, network, vault};
use anyhow::{Context, Result, bail, ensure};
use blake2::{
    Blake2b, Blake2b512, Digest,
    digest::consts::{U16, U32},
};
use parity_scale_codec::{Compact, Encode};
use rand_core::{OsRng, RngCore};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    net::{TcpStream, ToSocketAddrs},
    sync::{Mutex, atomic::Ordering},
    time::{Duration, Instant},
};
use tungstenite::{Message, WebSocket, stream::MaybeTlsStream};
use zeroize::Zeroizing;

const METADATA: &str = "9df974eb12efc6cef6f37a26b8918500f7655b69c4b0989d4dc8e597ec00f603";
const ED: u128 = 1_000_000_000;
const UNIT: u128 = 1_000_000_000_000;
const OFFLINE: &str = "Cannot verify Mainnet or its runtime. No transfer was submitted.";
const STALE: &str = "Transfer details changed or expired. Review again.";
// Retain a revocable token while a native prompt or network recheck is pending.
// The quote itself can be claimed only once.
struct Review {
    token: String,
    epoch: u32,
    quote: Option<Quote>,
}
impl Review {
    fn new(quote: Quote, epoch: u32) -> Self {
        Self {
            token: quote.token.clone(),
            epoch,
            quote: Some(quote),
        }
    }
    fn current(&self, token: &str, epoch: u32) -> bool {
        self.epoch == epoch && self.token == token
    }
    fn claim(&mut self, token: &str, epoch: u32) -> Option<Quote> {
        if !self.current(token, epoch) {
            return None;
        }
        self.quote
            .take()
            .filter(|q| q.created.elapsed() < Duration::from_secs(120))
    }
}
static REVIEW: Mutex<Option<Review>> = Mutex::new(None);
pub(crate) static SEND: Mutex<()> = Mutex::new(());

fn amount(text: &str) -> Result<u128> {
    let (whole, part) = text.split_once('.').unwrap_or((text, ""));
    ensure!(
        !whole.is_empty()
            && text.len() <= 40
            && part.len() <= 12
            && !text.ends_with('.')
            && whole
                .bytes()
                .chain(part.bytes())
                .all(|b| b.is_ascii_digit()),
        "Invalid amount"
    );
    let units = whole
        .parse::<u128>()?
        .checked_mul(UNIT)
        .context("Overflow")?;
    let fraction = if part.is_empty() {
        0
    } else {
        part.parse::<u128>()? * 10u128.pow(12 - part.len() as u32)
    };
    let total = units.checked_add(fraction).context("Overflow")?;
    ensure!(total > 0, "Zero amount");
    Ok(total)
}
fn bytes(s: &str) -> Result<Vec<u8>> {
    Ok(hex::decode(s.strip_prefix("0x").context("Hex")?)?)
}
fn hash(v: &Value) -> Result<[u8; 32]> {
    bytes(v.as_str().context("Hash")?)?
        .try_into()
        .ok()
        .context("Hash length")
}
fn id(addr: &str) -> Result<[u8; 32]> {
    hash(&json!(network::account(addr)?))
}
fn wire(b: impl AsRef<[u8]>) -> String {
    format!("0x{}", hex::encode(b))
}
fn tx_hash(b: &[u8]) -> String {
    wire(Blake2b::<U32>::digest(b))
}
fn ss58(a: &[u8; 32]) -> String {
    let mut account = vec![42];
    account.extend(a);
    let sum = Blake2b512::new()
        .chain_update(b"SS58PRE")
        .chain_update(&account)
        .finalize();
    account.extend(&sum[..2]);
    bs58::encode(account).into_string()
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Chain {
    genesis: &'static str,
    endpoint: &'static str,
    explorer: &'static str,
    metadata: &'static str,
    spec: u32,
}
const MAIN: Chain = Chain {
    genesis: network::GENESIS,
    endpoint: "wss://mf.life/mainnet-ws",
    explorer: "mainnet-explorer",
    metadata: METADATA,
    spec: 125,
};

struct Rpc(WebSocket<MaybeTlsStream<TcpStream>>, u32, Chain);
trait Node {
    fn chain(&self) -> Chain {
        MAIN
    }
    fn call(&mut self, method: &str, params: Value) -> Result<Value>;
}
impl Rpc {
    fn connect() -> Result<Self> {
        Self::on(MAIN)
    }
    fn on(chain: Chain) -> Result<Self> {
        let stream = ("mf.life", 443)
            .to_socket_addrs()?
            .take(4)
            .find_map(|a| TcpStream::connect_timeout(&a, Duration::from_secs(5)).ok())
            .context("Mainnet offline")?;
        stream.set_read_timeout(Some(Duration::from_secs(12)))?;
        stream.set_write_timeout(Some(Duration::from_secs(8)))?;
        let config = tungstenite::protocol::WebSocketConfig::default()
            .max_message_size(Some(8_000_000))
            .max_frame_size(Some(8_000_000));
        let (socket, _) =
            tungstenite::client_tls_with_config(chain.endpoint, stream, Some(config), None)
                .map_err(|_| anyhow::anyhow!("Mainnet unavailable"))?;
        let mut node = Self(socket, 0, chain);
        ensure!(
            node.call("chain_getBlockHash", json!([0]))? == chain.genesis,
            "Wrong network"
        );
        Ok(node)
    }
}
impl Node for Rpc {
    fn chain(&self) -> Chain {
        self.2
    }
    fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        self.1 += 1;
        self.0.send(Message::text(
            json!({"jsonrpc":"2.0","method":method,"params":params,"id":self.1}).to_string(),
        ))?;
        for _ in 0..8 {
            if let Message::Text(text) = self.0.read()? {
                ensure!(text.len() < 8_000_000, "Response size");
                let mut v: Value = serde_json::from_str(&text)?;
                ensure!(
                    v["id"] == self.1 && v["jsonrpc"] == "2.0" && v.get("error").is_none(),
                    "RPC error"
                );
                return Ok(v.get_mut("result").context("Missing result")?.take());
            }
        }
        bail!("RPC timeout")
    }
}
fn height(node: &mut impl Node, h: &str) -> Result<u32> {
    let header = node.call("chain_getHeader", json!([h]))?;
    Ok(u32::from_str_radix(
        header["number"]
            .as_str()
            .context("Height")?
            .strip_prefix("0x")
            .context("Height")?,
        16,
    )?)
}
fn balance(node: &mut impl Node, account: &[u8; 32], head: &str) -> Result<(u32, u128)> {
    let key = format!(
        "0x26aa394eea5630e07c48ae0c9558cef7b99d880ec681799c0cf30e8886371da9{}{}",
        hex::encode(Blake2b::<U16>::digest(account)),
        hex::encode(account)
    );
    let data = node.call("state_getStorage", json!([key, head]))?;
    if data.is_null() {
        return Ok((0, 0));
    }
    let b = bytes(data.as_str().context("Account")?)?;
    ensure!(b.len() == 80, "Unexpected account format");
    let free = u128::from_le_bytes(b[16..32].try_into()?);
    let frozen = u128::from_le_bytes(b[48..64].try_into()?);
    Ok((
        u32::from_le_bytes(b[..4].try_into()?),
        free.saturating_sub(frozen),
    ))
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Transfer {
    from: String,
    to: String,
    value: u128,
}
// The worker accepts only the fields of one native keep-alive payment.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Payment {
    tx: Transfer,
    nonce: u32,
    number: u32,
    head: [u8; 32],
    #[cfg(test)]
    testnet: bool,
}
impl Payment {
    pub(crate) fn payload(&self, sender: &str) -> Result<Vec<u8>> {
        ensure!(
            sender == self.tx.from
                && self.tx.to != sender
                && self.tx.value > 0
                && self.number > 0
                && self.number < u32::MAX - 64,
            "Invalid transfer"
        );
        id(sender)?;
        #[cfg(test)]
        let chain = if self.testnet { testnet::TEST } else { MAIN };
        #[cfg(not(test))]
        let chain = MAIN;
        Quote {
            tx: self.tx.clone(),
            nonce: self.nonce,
            number: self.number,
            head: self.head,
            chain,
            fee: 0,
            free: 0,
            token: String::new(),
            created: Instant::now(),
        }
        .payload()
    }
}
struct Quote {
    chain: Chain,
    tx: Transfer,
    fee: u128,
    free: u128,
    nonce: u32,
    number: u32,
    head: [u8; 32],
    token: String,
    created: Instant,
}
impl Quote {
    // Runtime 125, extrinsic v4. MultiAddress::Id, Sr25519, mortal 64-block era.
    fn call(&self) -> Result<Vec<u8>> {
        let mut call = vec![4, 3, 0];
        call.extend(id(&self.tx.to)?);
        call.extend(Compact(self.tx.value).encode());
        Ok(call)
    }
    fn extra(&self) -> Vec<u8> {
        let era = 5u16 | (((self.number % 64) as u16) << 4);
        let mut extra = era.encode();
        extra.extend(Compact(self.nonce).encode());
        extra.extend([0, 0]);
        extra
    }
    fn payload(&self) -> Result<Vec<u8>> {
        let mut data = self.call()?;
        data.extend(self.extra());
        data.extend(self.chain.spec.encode());
        data.extend(1u32.encode());
        data.extend(bytes(self.chain.genesis)?);
        data.extend(self.head);
        data.push(0);
        ensure!(data.len() <= 256, "Signing payload too large");
        Ok(data)
    }
    fn signed(&self, signature: [u8; 64]) -> Result<Vec<u8>> {
        let mut tx = vec![0x84, 0];
        tx.extend(id(&self.tx.from)?);
        tx.push(1);
        tx.extend(signature);
        tx.extend(self.extra());
        tx.extend(self.call()?);
        Ok(tx.encode())
    }
    fn remaining(&self) -> Option<u128> {
        self.free
            .checked_sub(self.tx.value)?
            .checked_sub(self.fee)
            .filter(|v| *v >= ED)
    }
    fn view(&self) -> Value {
        json!({"from":self.tx.from,"to":self.tx.to,"amount":self.tx.value.to_string(),"fee":self.fee.to_string(),"total":(self.tx.value+self.fee).to_string(),"remaining":self.remaining().map(|n|n.to_string()),"reserve":ED.to_string(),"token":self.token})
    }
    fn matches(&self, new: &Quote) -> bool {
        self.created.elapsed() < Duration::from_secs(120)
            && self.chain == new.chain
            && self.tx == new.tx
            && self.nonce == new.nonce
            && self.fee == new.fee
            && self.free == new.free
            && new.remaining().is_some()
    }
}
fn quote(node: &mut impl Node, tx: Transfer) -> Result<Quote> {
    let head = hash(&node.call("chain_getBlockHash", json!([]))?)?;
    let h = wire(head);
    let number = height(node, &h)?;
    ensure!(number > 0 && number < u32::MAX - 64, "Bad height");
    let version = node.call("state_getRuntimeVersion", json!([h]))?;
    ensure!(
        version["specName"] == "solochain-template-runtime"
            && version["specVersion"] == node.chain().spec
            && version["transactionVersion"] == 1,
        "Unsupported runtime"
    );
    let meta = node.call("state_getMetadata", json!([h]))?;
    ensure!(
        hex::encode(<sha2::Sha256 as sha2::Digest>::digest(bytes(
            meta.as_str().context("Metadata")?
        )?)) == node.chain().metadata,
        "Unexpected metadata"
    );
    let sender = id(&tx.from)?;
    let (nonce, free) = balance(node, &sender, &h)?;
    ensure!(
        node.call("system_accountNextIndex", json!([ss58(&sender)]))? == nonce,
        "Another transfer is queued"
    );
    if tx.value < ED {
        ensure!(
            balance(node, &id(&tx.to)?, &h)?.1 > 0,
            "Recipient needs minimum deposit"
        )
    }
    let mut token = [0u8; 24];
    OsRng
        .try_fill_bytes(&mut token)
        .map_err(|_| anyhow::anyhow!("Random source unavailable"))?;
    let mut q = Quote {
        chain: node.chain(),
        tx,
        fee: 0,
        free,
        nonce,
        number,
        head,
        token: hex::encode(token),
        created: Instant::now(),
    };
    q.fee = fee(node, &q)?;
    Ok(q)
}
fn fee(node: &mut impl Node, q: &Quote) -> Result<u128> {
    let info = node.call(
        "payment_queryInfo",
        json!([wire(q.signed([1; 64])?), wire(q.head)]),
    )?;
    let price = network::amount(&info["partialFee"])?;
    ensure!(price > 0, "Unknown fee");
    Ok(price)
}
// Search SCALE compact encoding widths from largest to smallest. A fee jump
// at a width boundary can make the previous tier's last unit the maximum.
fn maximize(q: &mut Quote, mut price: impl FnMut(&Quote) -> Result<u128>) -> Result<()> {
    let budget = q.free.checked_sub(ED).context("Insufficient funds")?;
    let mut upper = budget;
    while upper > 0 {
        let width = Compact(upper).encode().len();
        let lower = match width {
            1 => 1,
            2 => 1 << 6,
            4 => 1 << 14,
            5 => 1 << 30,
            _ => 1u128 << ((width - 2) * 8),
        };
        q.tx.value = upper;
        let estimate = price(q)?;
        ensure!(estimate > 0, "Unknown fee");
        let candidate = budget.saturating_sub(estimate).min(upper);
        if candidate >= lower {
            q.tx.value = candidate;
            q.fee = price(q)?;
            ensure!(q.fee == estimate && q.remaining().is_some(), "Fee changed");
            return Ok(());
        }
        upper = lower - 1;
    }
    bail!("Insufficient funds")
}
#[derive(Serialize, Deserialize, Clone)]
struct Receipt {
    hash: String,
    from: String,
    to: String,
    amount: String,
    fee: String,
    status: String,
    checked: u32,
    expires: u32,
    block: Option<u32>,
    paid: Option<String>,
}
pub(crate) fn has_pending(root: &std::path::Path) -> Result<bool> {
    if !root.join("wallet-v1.sqlite").try_exists()? {
        return Ok(false);
    }
    Ok(store(root)?.query_row(
        "SELECT EXISTS(SELECT 1 FROM transfers WHERE pending=1)",
        [],
        |row| row.get(0),
    )?)
}
fn store(root: &std::path::Path) -> Result<Connection> {
    let db = vault::open(root)?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS transfers(hash TEXT PRIMARY KEY, sender TEXT NOT NULL, pending INTEGER NOT NULL, receipt TEXT NOT NULL); CREATE UNIQUE INDEX IF NOT EXISTS one_pending ON transfers(sender) WHERE pending=1;")?;
    Ok(db)
}
fn latest(db: &Connection, from: &str) -> Result<Option<Receipt>> {
    let row: Option<String> = db
        .query_row(
            "SELECT receipt FROM transfers WHERE sender=?1 ORDER BY rowid DESC LIMIT 1",
            [from],
            |r| r.get(0),
        )
        .optional()?;
    Ok(row.map(|v| serde_json::from_str(&v)).transpose()?)
}
fn pending(db: &Connection, from: &str) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM transfers WHERE sender=?1 AND pending=1)",
        [from],
        |r| r.get(0),
    )?)
}
fn submit(db: &Connection, node: &mut impl Node, q: &Quote, signed: &[u8]) -> Result<Receipt> {
    ensure!(node.chain() == q.chain, "Wrong chain");
    let mut r = Receipt {
        hash: tx_hash(signed),
        from: q.tx.from.clone(),
        to: q.tx.to.clone(),
        amount: q.tx.value.to_string(),
        fee: q.fee.to_string(),
        status: "Pending".into(),
        checked: q.number - 1,
        expires: q.number + 64,
        block: None,
        paid: None,
    };
    // Durable intent precedes the only broadcast. On any ambiguity, reconcile by hash.
    db.execute(
        "INSERT INTO transfers VALUES(?1,?2,1,?3)",
        params![r.hash, r.from, serde_json::to_string(&r)?],
    )?;
    if !matches!(node.call("author_submitExtrinsic",json!([wire(signed)])),Ok(v) if v==r.hash) {
        r.status = "Uncertain".into();
        let _ = persist(db, &r);
    }
    Ok(r)
}
fn persist(db: &Connection, r: &Receipt) -> Result<()> {
    db.execute(
        "UPDATE transfers SET pending=?1,receipt=?2 WHERE hash=?3 AND pending=1",
        params![
            r.block.is_none() && r.status != "Expired",
            serde_json::to_string(r)?,
            r.hash
        ],
    )?;
    Ok(())
}
fn confirm_block(r: &mut Receipt, detail: &Value, n: u32, h: &str, index: usize) -> Result<()> {
    let block = &detail["block"];
    ensure!(
        block["number"] == n && block["hash"] == h && block["status"] == "finalized",
        "Not finalized"
    );
    let tx = detail["extrinsics"]
        .as_array()
        .context("Missing extrinsics")?
        .iter()
        .find(|t| {
            t["index"] == index
                && t["hash"] == r.hash
                && t["blockHash"] == h
                && t["blockNumber"] == n
                && t["status"] == "finalized"
        })
        .context("Missing matching transfer")?;
    let ok = tx["success"].as_bool().context("Unknown result")?;
    r.paid = network::amount(&tx["fee"]).ok().map(|v| v.to_string());
    r.status = if ok { "Finalized" } else { "Failed" }.into();
    r.block = Some(n);
    Ok(())
}
fn reconcile(
    r: &mut Receipt,
    node: &mut impl Node,
    http: &reqwest::blocking::Client,
) -> Result<()> {
    let finalized = wire(hash(&node.call("chain_getFinalizedHead", json!([]))?)?);
    let end = height(node, &finalized)?.min(r.expires).min(r.checked + 8);
    for n in r.checked + 1..=end {
        let h = wire(hash(&node.call("chain_getBlockHash", json!([n]))?)?);
        let block = node.call("chain_getBlock", json!([h]))?;
        let header = &block["block"]["header"];
        ensure!(
            u32::from_str_radix(
                header["number"]
                    .as_str()
                    .context("Block height")?
                    .strip_prefix("0x")
                    .context("Hex")?,
                16
            )? == n,
            "Unexpected height"
        );
        let extrinsics = block["block"]["extrinsics"]
            .as_array()
            .context("Missing transactions")?;
        for (i, ext) in extrinsics.iter().enumerate() {
            if tx_hash(&bytes(ext.as_str().context("Transaction")?)?) == r.hash {
                let detail = network::get(http, &format!("{}/blocks/{n}", node.chain().explorer))?;
                return confirm_block(r, &detail, n, &h, i);
            }
        }
        r.checked = n;
    }
    if r.checked == r.expires {
        r.status = "Expired".into()
    }
    Ok(())
}

#[tauri::command]
pub async fn review_transfer(
    rig: App<'_>,
    from: String,
    to: String,
    amount_text: String,
    maximum: Option<bool>,
) -> Result<Value, String> {
    let state = rig.inner().clone();
    let epoch = state.wallet_epoch.load(Ordering::Acquire);
    let root = rig.root.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<Value, String> {
        id(&from).map_err(|_| "Invalid sender.")?;
        id(&to).map_err(|_| "Enter a valid Mainnet mfcx address.")?;
        if from == to {
            return Err("Choose a different recipient.".into());
        }
        let maximum = maximum.unwrap_or(false);
        // Bootstrap at the reserve amount so that new recipients are checked
        // against the computed value rather than an arbitrary small probe.
        let value = if maximum {
            ED
        } else {
            amount(&amount_text)
                .map_err(|_| "Use a positive amount with up to 12 decimal places.")?
        };
        let db = store(&root).map_err(|_| "Local storage unavailable.")?;
        if !db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM accounts WHERE address=?1 AND version=1)",
                [&from],
                |r| r.get::<_, bool>(0),
            )
            .unwrap_or(false)
        {
            return Err("Select a local account.".into());
        }
        if pending(&db, &from).unwrap_or(true) {
            return Err("Wait for the previous transaction to settle.".into());
        }
        let mut node = Rpc::connect().map_err(|_| OFFLINE)?;
        let mut q = quote(&mut node, Transfer { from, to, value }).map_err(|e| {
            match e.to_string().as_str() {
                "Recipient needs minimum deposit" => {
                    "The recipient needs at least 0.001 MFC to open an account."
                }
                "Another transfer is queued" => "Wait for the previous transfer to settle.",
                _ => OFFLINE,
            }
        })?;
        if maximum {
            maximize(&mut q, |candidate| fee(&mut node, candidate)).map_err(|e| {
                if e.to_string() == "Insufficient funds" {
                    "Insufficient funds after fee and reserve."
                } else {
                    OFFLINE
                }
            })?;
            if q.tx.value < ED {
                let recipient = id(&q.tx.to).map_err(|_| OFFLINE)?;
                let (_, funds) =
                    balance(&mut node, &recipient, &wire(q.head)).map_err(|_| OFFLINE)?;
                if funds == 0 {
                    return Err("The recipient needs at least 0.001 MFC to open an account.".into());
                }
            }
            return Ok(json!({
                "amount": display_mfc(q.tx.value),
                "fee": q.fee.to_string(),
                "remaining": q.remaining().map(|n| n.to_string())
            }));
        }
        if q.remaining().is_none() {
            return Err(
                "Insufficient spendable funds for amount, fee and the 0.001 MFC reserve.".into(),
            );
        }
        let view = q.view();
        if state.wallet_epoch.load(Ordering::Acquire) != epoch
            || state.exiting.load(Ordering::Acquire)
        {
            return Err(STALE.into());
        }
        *REVIEW.lock().unwrap() = Some(Review::new(q, epoch));
        Ok(view)
    })
    .await
    .map_err(|_| OFFLINE)?
}
fn revoke(slot: &mut Option<Review>, token: &str) {
    if slot.as_ref().is_some_and(|q| q.token == token) {
        *slot = None;
    }
}

#[tauri::command]
pub fn cancel_transfer(token: String) {
    revoke(&mut REVIEW.lock().unwrap(), &token)
}

fn display_mfc(units: u128) -> String {
    let whole = units / UNIT;
    let fraction = units % UNIT;
    if fraction == 0 {
        return whole.to_string();
    }
    format!("{whole}.{fraction:012}")
        .trim_end_matches('0')
        .to_owned()
}
fn consent_text(q: &Quote) -> String {
    format!(
        "Send {} MFC on Mainnet?\n\nFrom\n{}\n\nTo\n{}\n\nEstimated fee: {} MFC\nEstimated total: {} MFC{}\n\nOnly approve if both addresses and the amount are correct. This payment cannot be reversed.",
        display_mfc(q.tx.value),
        q.tx.from,
        q.tx.to,
        display_mfc(q.fee),
        display_mfc(q.tx.value + q.fee),
        if q.fee > q.tx.value {
            "\nWarning: The fee exceeds the payment amount."
        } else {
            ""
        }
    )
}
#[tauri::command]
pub async fn confirm_transfer(
    window: tauri::WebviewWindow,
    rig: App<'_>,
    token: String,
    password: String,
) -> Result<Value, String> {
    let password = Zeroizing::new(password);
    if window.label() != "main" || !window.is_focused().unwrap_or(false) {
        return Err(STALE.into());
    }
    let owner = crate::platform::dialog_owner(&window).map_err(|_| STALE)?;
    let state = rig.inner().clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<Value, String> {
        let _lock = SEND.try_lock().map_err(|_| "A transfer is in progress.")?;
        let current =
            || {
                !state.exiting.load(Ordering::Acquire)
                    && REVIEW.lock().unwrap().as_ref().is_some_and(|r| {
                        r.current(&token, state.wallet_epoch.load(Ordering::Acquire))
                    })
            };
        let q = REVIEW
            .lock()
            .unwrap()
            .as_mut()
            .and_then(|r| r.claim(&token, state.wallet_epoch.load(Ordering::Acquire)))
            .ok_or(STALE)?;
        if !current() {
            return Err(STALE.into());
        }
        if q.chain != MAIN || !crate::platform::confirm_payment(owner, &consent_text(&q)) {
            return Err("Transfer cancelled. Nothing was signed.".into());
        }
        if !current() || q.created.elapsed() >= Duration::from_secs(120) {
            return Err(STALE.into());
        }
        let db = store(&state.root).map_err(|_| "Local storage unavailable.")?;
        if pending(&db, &q.tx.from).unwrap_or(true) {
            return Err("Wait for the previous transaction.".into());
        }
        let mut node = Rpc::connect().map_err(|_| OFFLINE)?;
        let receipt = execute(&db, &mut node, &q, &password, current)?;
        Ok(json!(receipt))
    })
    .await
    .map_err(|_| "Check the last transaction before retrying.")?
}
fn execute(
    db: &Connection,
    node: &mut impl Node,
    q: &Quote,
    password: &str,
    current: impl Fn() -> bool,
) -> Result<Receipt, String> {
    if !current() || node.chain() != q.chain || pending(db, &q.tx.from).unwrap_or(true) {
        return Err(STALE.into());
    }
    let fresh = quote(node, q.tx.clone()).map_err(|_| OFFLINE)?;
    if !current() || !q.matches(&fresh) {
        return Err(STALE.into());
    }
    let signature = vault::sign_transfer(
        db,
        &fresh.tx.from,
        password,
        Payment {
            tx: fresh.tx.clone(),
            nonce: fresh.nonce,
            number: fresh.number,
            head: fresh.head,
            #[cfg(test)]
            testnet: fresh.chain == testnet::TEST,
        },
    )
    .map_err(|_| "Could not unlock the account. Review and check your password.")?;

    if !current() || !q.matches(&fresh) {
        return Err(STALE.into());
    }
    let public = schnorrkel::PublicKey::from_bytes(&id(&fresh.tx.from).map_err(|_| STALE)?)
        .map_err(|_| STALE)?;
    let proof = schnorrkel::Signature::from_bytes(&signature).map_err(|_| STALE)?;
    public
        .verify_simple(b"substrate", &fresh.payload().map_err(|_| STALE)?, &proof)
        .map_err(|_| STALE)?;
    let signed = fresh.signed(signature).map_err(|_| STALE)?;
    if !current() {
        return Err(STALE.into());
    }
    let receipt = submit(db, node, &fresh, &signed)
        .map_err(|_| "Could not record the transfer. Nothing was submitted.")?;
    Ok(receipt)
}

#[cfg(test)]
mod testnet;
static SCAN: Mutex<()> = Mutex::new(());
pub(crate) fn check_pending(state: &crate::Rig) -> Result<()> {
    let db = store(&state.root)?;
    let senders = db
        .prepare("SELECT sender FROM transfers WHERE pending=1")?
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for sender in senders {
        if !state.alerts.outgoing() {
            break;
        }
        if network::account(&sender).is_ok() {
            let _ = status(state, &sender);
        }
    }
    Ok(())
}
fn status(state: &crate::Rig, topic: &str) -> Result<Value> {
    let _guard = SCAN
        .lock()
        .map_err(|_| anyhow::anyhow!("Status unavailable"))?;
    let db = store(&state.root)?;
    let Some(mut r) = latest(&db, topic)? else {
        return Ok(Value::Null);
    };
    let mut offline = false;
    if matches!(r.status.as_str(), "Pending" | "Uncertain") && pending(&db, topic)? {
        offline = Rpc::connect()
            .and_then(|mut node| reconcile(&mut r, &mut node, &state.http))
            .is_err();
        persist(&db, &r)?;
        use crate::notifications::Event;
        match r.status.as_str() {
            "Finalized" => {
                if let Ok(n) = r.amount.parse() {
                    state.alerts.emit(Event::Finalized(n));
                }
            }
            "Failed" => state.alerts.emit(Event::Failed),
            "Expired" => state.alerts.emit(Event::Expired),
            _ => {}
        }
    }
    let mut result = json!(r);
    result["offline"] = json!(offline);
    Ok(result)
}
#[tauri::command]
pub async fn transfer_status(rig: App<'_>, topic: String) -> Result<Value, String> {
    network::account(&topic).map_err(|_| "Invalid account")?;
    let state = rig.inner().clone();
    tauri::async_runtime::spawn_blocking(move || status(&state, &topic))
        .await
        .map_err(|_| "Status unavailable")?
        .map_err(|_| "Status unavailable".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    const FROM: &str = "mfcx1qpnfxw737dc8pmu8h5ge3tea4n8tp9fr07qr70fjk9e7ddp9a4uhy7av9w2";
    fn dest() -> String {
        let mut data = [17u8; 33];
        data[0] = 0;
        bech32::encode::<bech32::Bech32m>(bech32::Hrp::parse("mfcx").unwrap(), &data).unwrap()
    }
    fn fixture() -> Quote {
        Quote {
            chain: MAIN,
            tx: Transfer {
                from: FROM.into(),
                to: dest(),
                value: 1234567890123,
            },
            fee: 100,
            free: 2 * UNIT,
            nonce: 3,
            number: 400001,
            head: [34; 32],
            token: "test".into(),
            created: Instant::now(),
        }
    }
    #[test]
    fn maximum_reserves_fee_and_handles_compact_boundaries() {
        let mut q = fixture();
        q.free = ED + 10;
        assert!(maximize(&mut q, |_| Ok(10)).is_err());
        for threshold in [64u128, 1 << 14, 1 << 30, 1 << 32, 1 << 64, 1 << 120] {
            q.free = ED + threshold + 10;
            maximize(&mut q, |x| Ok(if x.tx.value >= threshold { 11 } else { 9 })).unwrap();
            assert_eq!(q.tx.value, threshold - 1);
            assert_eq!(q.remaining(), Some(ED + 2));
        }
        q.free = 2 * UNIT;
        maximize(&mut q, |_| Ok(123)).unwrap();
        assert_eq!(q.remaining(), Some(ED));
        let mut n = 0;
        assert!(
            maximize(&mut q, |_| {
                n += 1;
                Ok(n)
            })
            .is_err()
        );
    }
    #[test]
    fn exact_amounts() {
        for invalid in [
            "",
            "0",
            "-1",
            "1e3",
            "1.",
            "1.1.1",
            "0.0000000000001",
            "340282366920938463463374608",
        ] {
            assert!(amount(invalid).is_err())
        }
        assert_eq!(amount("0.000000000001").unwrap(), 1);
        assert_eq!(amount("1.234567890123").unwrap(), fixture().tx.value);
        let mut q = fixture();
        q.free = q.tx.value + q.fee + ED;
        assert_eq!(q.remaining(), Some(ED));
        q.free -= 1;
        assert_eq!(q.remaining(), None);
    }
    #[test]
    fn polkadot_js_vector() {
        let q = fixture();
        assert_eq!(
            hex::encode(q.payload().unwrap()),
            "04030011111111111111111111111111111111111111111111111111111111111111110bcb04fb711f0115000c00007d000000010000001a468127d7396489006914e0b82cbf7638f0447b044b41e0b64a456e1be2be7e222222222222222222222222222222222222222222222222222222222222222200"
        );
        let encoded = q.signed([1; 64]).unwrap();
        assert_eq!(encoded.len(), 148);
        assert_eq!(&encoded[..4], &[0x49, 2, 132, 0]);
    }
    #[test]
    fn native_consent_is_exact_and_cancellation_scoped() {
        let q = fixture();
        let text = consent_text(&q);
        assert!(
            text.contains(&q.tx.from)
                && text.contains(&q.tx.to)
                && text.contains("1.234567890123 MFC")
        );
        assert_eq!(display_mfc(1), "0.000000000001");
        let mut small = fixture();
        small.tx.value = 1;
        assert!(consent_text(&small).contains("Send 0.000000000001 MFC"));
        assert!(consent_text(&small).contains("fee exceeds"));
        assert!(!text.contains("fee exceeds"));
        let mut slot = Some(Review::new(q, 0));
        revoke(&mut slot, "wrong");
        assert!(slot.is_some());
        revoke(&mut slot, "test");
        assert!(slot.is_none());
    }
    #[test]
    fn locked_or_cancelled_reviews_cannot_be_used() {
        let mut r = Review::new(fixture(), 7);
        assert!(r.claim("wrong", 7).is_none());
        assert!(r.claim("test", 8).is_none());
        assert!(r.claim("test", 7).is_some());
        assert!(r.claim("test", 7).is_none());
        assert!(!r.current("test", 8));
        let mut slot = Some(r);
        revoke(&mut slot, "test");
        assert!(slot.is_none());
        let mut stale = fixture();
        stale.created -= Duration::from_secs(121);
        assert!(Review::new(stale, 7).claim("test", 7).is_none());
        let db = Connection::open_in_memory().unwrap();
        let mut node = Lost(0);
        assert_eq!(
            execute(&db, &mut node, &fixture(), "fixture", || false)
                .err()
                .as_deref(),
            Some(STALE)
        );
        assert_eq!(node.0, 0);
    }
    #[test]
    fn review_fails_closed() {
        let q = fixture();
        let mut other = fixture();
        assert!(q.matches(&other));
        other.tx.value += 1;
        assert!(!q.matches(&other));
        other = fixture();
        other.tx.to = FROM.into();
        assert!(!q.matches(&other));
        other = fixture();
        other.fee += 1;
        assert!(!q.matches(&other));
        other = fixture();
        other.free += 1;
        assert!(!q.matches(&other));
        other = fixture();
        other.chain = testnet::TEST;
        assert!(!q.matches(&other));
        other = fixture();
        other.nonce += 1;
        assert!(!q.matches(&other));
        other = fixture();
        other.created -= Duration::from_secs(121);
        assert!(!other.matches(&q));
    }
    struct Lost(u32);
    impl Node for Lost {
        fn call(&mut self, method: &str, _: Value) -> Result<Value> {
            assert_eq!(method, "author_submitExtrinsic");
            self.0 += 1;
            bail!("Disconnected")
        }
    }
    #[test]
    fn wrong_network_never_reaches_broadcast() {
        let mut q = fixture();
        q.chain = testnet::TEST;
        let db = Connection::open_in_memory().unwrap();
        let mut node = Lost(0);
        assert!(submit(&db, &mut node, &q, b"fixture").is_err());
        assert_eq!(node.0, 0);
        assert_eq!(
            execute(&db, &mut node, &q, "test", || true)
                .err()
                .as_deref(),
            Some(STALE)
        );
    }
    #[test]
    fn signed_fixture_stays_offline() {
        let q = fixture();
        let root = std::env::temp_dir().join(format!("mymfc-sign-test-{}", OsRng.next_u64()));
        std::fs::create_dir(&root).unwrap();
        {
            let db = store(&root).unwrap();
            let password = "public fixture password";
            vault::insert(&db, &[0u8; 16], FROM, password).unwrap();
            // Fictional checkpoint prevents this fixture from being a valid live transfer.
            let payload = q.payload().unwrap();
            let signature = vault::sign_transfer(
                &db,
                FROM,
                password,
                Payment {
                    tx: q.tx.clone(),
                    nonce: q.nonce,
                    number: q.number,
                    head: q.head,
                    testnet: false,
                },
            )
            .unwrap();
            let encoded = q.signed(signature).unwrap();
            let key = schnorrkel::PublicKey::from_bytes(&encoded[4..36]).unwrap();
            let sig = schnorrkel::Signature::from_bytes(&encoded[37..101]).unwrap();
            key.verify_simple(b"substrate", &payload, &sig).unwrap();
            let mut fake = Lost(0);
            let result = submit(&db, &mut fake, &q, &encoded).unwrap();
            assert_eq!(result.hash, tx_hash(&encoded));
            assert_eq!(result.status, "Uncertain");
            assert_eq!(fake.0, 1);
        }
        std::fs::remove_file(root.join("wallet-v1.sqlite")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
    #[test]
    fn ambiguity_survives_restart() {
        let root = std::env::temp_dir().join(format!("mymfc-tx-{}", OsRng.next_u64()));
        std::fs::create_dir(&root).unwrap();
        let mut node = Lost(0);
        let q = fixture();
        {
            let db = store(&root).unwrap();
            submit(&db, &mut node, &q, b"fixture").unwrap();
        }
        {
            let db = store(&root).unwrap();
            let mut r = latest(&db, FROM).unwrap().unwrap();
            assert_eq!(r.status, "Uncertain");
            assert!(submit(&db, &mut node, &q, b"other").is_err());
            assert_eq!(node.0, 1);
            let mut detail = json!({"block":{"number":1,"hash":"h","status":"finalized"},"extrinsics":[{"index":0,"hash":r.hash,"blockNumber":1,"blockHash":"h","status":"finalized","success":false,"fee":"51"}]});
            assert!(confirm_block(&mut r, &detail, 1, "other", 0).is_err());
            confirm_block(&mut r, &detail, 1, "h", 0).unwrap();
            assert_eq!(r.status, "Failed");
            detail["extrinsics"][0]["success"] = json!(true);
            confirm_block(&mut r, &detail, 1, "h", 0).unwrap();
            assert_eq!(r.status, "Finalized");
            persist(&db, &r).unwrap();
            assert!(!pending(&db, FROM).unwrap());
        }
        std::fs::remove_file(root.join("wallet-v1.sqlite")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
    #[test]
    #[ignore = "read-only Mainnet fee query with public vector, no signing or submission"]
    fn public_fee() {
        let mut node = Rpc::connect().unwrap();
        let mut q = quote(&mut node, fixture().tx).unwrap();
        assert!(q.fee > 0);
        // Synthetic spendable budget. Only the unsigned fee probes use live RPC.
        q.free = UNIT;
        maximize(&mut q, |candidate| fee(&mut node, candidate)).unwrap();
        assert_eq!(q.remaining(), Some(ED));
    }
}
