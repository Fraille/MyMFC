//! Explicit opt-in only. No configuration, keys or database from the application.
use super::*;
use std::{fs, thread::sleep};
pub(super) const TEST: Chain = Chain {
    genesis: "0xfb9eb1e056d815df2090d33f049d1e823430eb7d700cc12eb6949acac470382a",
    endpoint: "wss://mf.life/ws",
    explorer: "explorer",
    metadata: "fb3735546ac2e923323b25e807092125a6dcc661e00124082c45c85a374c077b",
    spec: 127,
};

fn tm(addr: &str) -> Result<String> {
    let (_, data) = bech32::decode(addr)?;
    Ok(bech32::encode::<bech32::Bech32m>(
        bech32::Hrp::parse("tmfcx")?,
        &data,
    )?)
}
fn account(db: &Connection, pass: &str) -> Result<String> {
    let mut entropy = Zeroizing::new([0u8; 16]);
    OsRng
        .try_fill_bytes(&mut *entropy)
        .map_err(|_| anyhow::anyhow!("Random source"))?;
    // The isolated vault indexes the same 32-byte account ID using its native HRP.
    // Only tmfcx is passed to the test faucet. On-chain calls carry raw IDs.
    let addr = vault::address(&*entropy)?;
    vault::insert(db, &*entropy, &addr, pass)?;
    Ok(addr)
}
fn at(node: &mut Rpc, address: &str, finalized: bool) -> Result<u128> {
    let h = node.call(
        if finalized {
            "chain_getFinalizedHead"
        } else {
            "chain_getBlockHash"
        },
        json!([]),
    )?;
    Ok(balance(node, &id(address)?, &wire(hash(&h)?))?.1)
}
#[test]
#[ignore = "Explicit Testnet 2 faucet claim and one test transfer only"]
fn testnet_two_roundtrip() -> Result<()> {
    ensure!(
        std::env::var("MYMFC_TESTNET2").as_deref() == Ok("one-transfer"),
        "Testnet consent required"
    );
    ensure!(
        TEST.genesis != MAIN.genesis && TEST.endpoint == "wss://mf.life/ws",
        "Wrong network"
    );
    let mut node = Rpc::on(TEST)?;
    let http = network::client()?;
    let status = network::get(&http, "testnet2-faucet/status")?;
    ensure!(
        status["genesisHash"] == TEST.genesis && status["available"] == true,
        "Testnet 2 faucet unavailable"
    );
    let dir = std::env::temp_dir().join(format!("MyMFC-Testnet2-{}", OsRng.next_u64()));
    fs::create_dir(&dir)?;
    let mut secret = Zeroizing::new([0u8; 32]);
    OsRng
        .try_fill_bytes(&mut *secret)
        .map_err(|_| anyhow::anyhow!("Random source"))?;
    let pass = Zeroizing::new(hex::encode(secret.as_slice()));
    let db = store(&dir)?;
    let from = account(&db, &pass)?;
    let to = account(&db, &pass)?;
    ensure!(
        from != to && at(&mut node, &from, false)? == 0 && at(&mut node, &to, false)? == 0,
        "Expected empty temporary accounts"
    );
    let tx = Transfer {
        from: from.clone(),
        to: to.clone(),
        value: amount("0.01")?,
    };
    let probe = quote(&mut node, tx.clone())?;
    ensure!(
        probe.chain == TEST && probe.remaining().is_none(),
        "Unexpected preflight"
    );
    println!("Testnet 2 genesis and runtime verified. Requesting test funds.");
    let response = http
        .post("https://mf.life/api/testnet2-faucet/claim")
        .timeout(Duration::from_secs(60))
        .header("Origin", "https://mf.life")
        .header("Content-Type", "application/json")
        .body(json!({"address":tm(&from)?}).to_string())
        .send()?;
    let code = response.status();
    let result: Value = serde_json::from_slice(&response.bytes()?)?;
    ensure!(
        code.is_success() && hash(&result["txHash"]).is_ok(),
        "Test faucet: {code} {}",
        result["error"]
    );
    println!("Test faucet tx {}", result["txHash"]);
    let start = Instant::now();
    let before = loop {
        let mut n = Rpc::on(TEST)?;
        let b = at(&mut n, &from, true)?;
        if b > 0 {
            break b;
        }
        ensure!(start.elapsed().as_secs() < 240, "Funding not yet finalized");
        sleep(Duration::from_secs(6));
    };
    let mut n = Rpc::on(TEST)?;
    let review = quote(&mut n, tx.clone())?;
    ensure!(
        review.chain == TEST
            && review.free == before
            && review.remaining().is_some()
            && review.fee < UNIT / 10,
        "Refuse unexpected test fee or balance"
    );
    println!(
        "Test units: funded {before}, amount {}, fee {}",
        tx.value, review.fee
    );
    let receipt = execute(&db, &mut n, &review, &pass, || true).map_err(anyhow::Error::msg)?;
    println!("Testnet transfer {} {}", receipt.hash, receipt.status);
    drop(db);
    let db = store(&dir)?;
    ensure!(pending(&db, &from)?, "Missing checkpoint");
    let mut r = latest(&db, &from)?.context("No persisted transaction")?;
    let start = Instant::now();
    while pending(&db, &from)? {
        ensure!(start.elapsed().as_secs() < 480, "Finality timeout");
        sleep(Duration::from_secs(6));
        if let Err(e) = Rpc::on(TEST).and_then(|mut node| reconcile(&mut r, &mut node, &http)) {
            println!("Waiting for index: {e}");
        }
        persist(&db, &r)?;
    }
    ensure!(r.status == "Finalized", "Test result: {}", r.status);
    let mut node = Rpc::on(TEST)?;
    let after = at(&mut node, &from, true)?;
    let received = at(&mut node, &to, true)?;
    let paid = before
        .checked_sub(after)
        .and_then(|n| n.checked_sub(received))
        .context("Fee")?;
    ensure!(
        received == tx.value && paid > 0 && r.paid.as_ref().is_none_or(|p| p == &paid.to_string()),
        "Balance mismatch"
    );
    println!(
        "Finalized {:?} sender {after}, recipient {received}, paid {paid}",
        r.block
    );
    drop(db);
    fs::remove_file(dir.join("wallet-v1.sqlite"))?;
    fs::remove_dir(dir)?;
    Ok(())
}
