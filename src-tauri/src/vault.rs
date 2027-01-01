//! Local Mainnet seed custody. Only reviewed native transfers can request a signature.
pub mod backup;
pub(crate) mod worker;
use worker::{Reply, Request, Secret, call};
type Record = ([u8; 16], [u8; 24], Vec<u8>);
use crate::{App, network};
use anyhow::{Context, Result, ensure};
use argon2::{Algorithm, Argon2, Params, Version};
use bip39::{Language, Mnemonic};
use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Payload},
};
use rand_core::{OsRng, RngCore};
use rusqlite::{Connection, params};
use schnorrkel::ExpansionMode;
use std::{path::Path, sync::Mutex};
use zeroize::Zeroizing;

pub(crate) static BUSY: Mutex<()> = Mutex::new(());
const INVALID: &str = "Check the English recovery phrase and its word order.";
const FAILED: &str = "Could not verify the password and local account.";
const STORAGE: &str = "Local account storage unavailable.";
pub(crate) fn open(root: &Path) -> Result<Connection> {
    let db = crate::platform::database(&root.join("wallet-v1.sqlite"), false)?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA synchronous=FULL; CREATE TABLE IF NOT EXISTS accounts(address TEXT PRIMARY KEY NOT NULL, version INTEGER NOT NULL, salt BLOB NOT NULL, nonce BLOB NOT NULL, sealed BLOB NOT NULL);")?;
    Ok(db)
}
fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0u8; N];
    OsRng
        .try_fill_bytes(&mut bytes)
        .map_err(|_| anyhow::anyhow!("Random source unavailable"))?;
    Ok(bytes)
}
fn parse(phrase: &str) -> Result<Zeroizing<Vec<u8>>> {
    ensure!(phrase.len() <= 512 && phrase.is_ascii(), "Invalid phrase");
    let lower = Zeroizing::new(phrase.to_ascii_lowercase());
    let words = Mnemonic::parse_in_normalized(Language::English, lower.trim())?;
    ensure!(
        matches!(words.word_count(), 12 | 15 | 18 | 21 | 24),
        "Unsupported word count"
    );
    Ok(Zeroizing::new(words.to_entropy()))
}
pub(crate) fn address(entropy: &[u8]) -> Result<String> {
    let mini = substrate_bip39::mini_secret_from_entropy(entropy, "")
        .map_err(|_| anyhow::anyhow!("Invalid entropy"))?;
    let public = mini.expand_to_public(ExpansionMode::Ed25519);
    let mut data = [0u8; 33];
    data[1..].copy_from_slice(&public.to_bytes());
    let addr = bech32::encode::<bech32::Bech32m>(bech32::Hrp::parse("mfcx")?, &data)?;
    network::account(&addr)?;
    Ok(addr)
}
const LOCAL_MIN: usize = 8;

fn cipher(password: &str, salt: &[u8], minimum: usize) -> Result<XChaCha20Poly1305> {
    ensure!(
        (minimum..=256).contains(&password.chars().count())
            && !password.trim().is_empty()
            && salt.len() == 16,
        "Invalid password or salt"
    );
    let params =
        Params::new(65536, 3, 1, Some(32)).map_err(|_| anyhow::anyhow!("Invalid parameters"))?;
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, &mut *key)
        .map_err(|_| anyhow::anyhow!("Key derivation failed"))?;
    Ok(XChaCha20Poly1305::new((&*key).into()))
}
fn aad(addr: &str) -> String {
    format!("MyMFC:mainnet:sr25519:v1:{addr}")
}
#[cfg(test)]
pub(crate) fn insert(
    db: &Connection,
    entropy: &[u8],
    expected: &str,
    password: &str,
) -> Result<()> {
    store_record(db, expected, seal(entropy, expected, password)?)
}
fn store_record(db: &Connection, expected: &str, record: Record) -> Result<()> {
    let (salt, nonce, ciphertext) = record;
    db.execute(
        "INSERT INTO accounts VALUES(?1,1,?2,?3,?4)",
        params![expected, salt.as_slice(), nonce.as_slice(), ciphertext],
    )?;
    Ok(())
}
fn seal(entropy: &[u8], expected: &str, password: &str) -> Result<Record> {
    ensure!(address(entropy)? == expected, "Address mismatch");
    let salt = random::<16>()?;
    let nonce = random::<24>()?;
    let enc = cipher(password, &salt, LOCAL_MIN)?;
    let ciphertext = enc.encrypt(
        XNonce::from_slice(&nonce),
        Payload {
            msg: entropy,
            aad: aad(expected).as_bytes(),
        },
    )?;
    Ok((salt, nonce, ciphertext))
}
fn record(db: &Connection, addr: &str) -> Result<Record> {
    network::account(addr)?;
    let (salt, nonce, sealed): (Vec<u8>, Vec<u8>, Vec<u8>) = db.query_row(
        "SELECT salt,nonce,sealed FROM accounts WHERE address=?1 AND version=1",
        [addr],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    ensure!(
        nonce.len() == 24 && (32..=48).contains(&sealed.len()),
        "Invalid record"
    );
    Ok((
        salt.try_into().map_err(|_| anyhow::anyhow!("Salt"))?,
        nonce.try_into().map_err(|_| anyhow::anyhow!("Nonce"))?,
        sealed,
    ))
}
fn unlock(record: Record, addr: &str, password: &str) -> Result<Zeroizing<Vec<u8>>> {
    let (salt, nonce, sealed) = record;
    let enc = cipher(password, &salt, LOCAL_MIN)?;
    let secret = Zeroizing::new(enc.decrypt(
        XNonce::from_slice(&nonce),
        Payload {
            msg: &sealed,
            aad: aad(addr).as_bytes(),
        },
    )?);
    ensure!(address(&secret)? == addr, "Invalid address");
    Ok(secret)
}
fn verify(db: &Connection, addr: &str, password: &str) -> Result<()> {
    ensure!(
        matches!(
            call(Request::Verify(
                record(db, addr)?,
                addr.into(),
                Secret::new(password)
            ))?,
            Reply::Verified
        ),
        "Verification failed"
    );
    Ok(())
}
pub(crate) fn sign_transfer(
    db: &Connection,
    addr: &str,
    password: &str,
    payment: crate::transfer::Payment,
) -> Result<[u8; 64]> {
    let _guard = BUSY.try_lock().ok().context("Wallet busy")?;
    let Reply::Signature(bytes) = call(Request::Sign(
        record(db, addr)?,
        addr.into(),
        Secret::new(password),
        payment,
    ))?
    else {
        anyhow::bail!("Signing failed")
    };
    bytes
        .try_into()
        .map_err(|_| anyhow::anyhow!("Invalid signature"))
}
fn sign(secret: &[u8], payload: &[u8]) -> Result<[u8; 64]> {
    let pair = substrate_bip39::mini_secret_from_entropy(secret, "")
        .map_err(|_| anyhow::anyhow!("Invalid account"))?
        .expand_to_keypair(ExpansionMode::Ed25519);
    let signature = pair.sign_simple(b"substrate", payload);
    pair.public
        .verify_simple(b"substrate", payload, &signature)
        .map_err(|_| anyhow::anyhow!("Signature verification failed"))?;
    Ok(signature.to_bytes())
}
pub(crate) fn list(db: &Connection) -> Result<Vec<String>> {
    let mut q = db.prepare("SELECT address FROM accounts ORDER BY rowid")?;
    let rows = q
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for addr in &rows {
        network::account(addr)?;
    }
    Ok(rows)
}
#[tauri::command]
pub fn local_accounts(rig: App) -> Result<Vec<String>, String> {
    open(&rig.root)
        .and_then(|db| list(&db))
        .map_err(|_| STORAGE.into())
}
#[tauri::command]
pub async fn new_phrase() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| match call(Request::Generate) {
        Ok(Reply::Phrase(mut words)) => Ok(std::mem::take(&mut words.0)),
        _ => Err("Could not create phrase".into()),
    })
    .await
    .map_err(|_| STORAGE)?
}
#[tauri::command]
pub async fn preview_phrase(phrase: String) -> Result<String, String> {
    let phrase = Secret(phrase);
    tauri::async_runtime::spawn_blocking(move || match call(Request::Preview(phrase)) {
        Ok(Reply::Address(a)) => Ok(a),
        _ => Err(INVALID.into()),
    })
    .await
    .map_err(|_| INVALID)?
}
#[tauri::command]
pub async fn save_local_account(
    rig: App<'_>,
    phrase: String,
    password: String,
    expected: String,
) -> Result<String, String> {
    let root = rig.root.clone();
    let phrase = Zeroizing::new(phrase);
    let password = Zeroizing::new(password);
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = BUSY
            .try_lock()
            .map_err(|_| "Another wallet operation is in progress.")?;
        let Reply::Sealed(sealed) = call(Request::Import(
            Secret::new(&phrase),
            expected.clone(),
            Secret::new(&password),
        ))
        .map_err(|_| INVALID)?
        else {
            return Err(INVALID);
        };
        let db = open(&root).map_err(|_| STORAGE)?;
        if list(&db).map_err(|_| STORAGE)?.contains(&expected) {
            return Err("This local account already exists. Its password was not changed.");
        }
        let tx = db.unchecked_transaction().map_err(|_| STORAGE)?;
        store_record(&tx, &expected, sealed)
            .map_err(|_| "Could not encrypt or store the account.")?;
        verify(&tx, &expected, &password).map_err(|_| STORAGE)?;
        tx.commit().map_err(|_| STORAGE)?;
        Ok(expected)
    })
    .await
    .map_err(|_| STORAGE)?
    .map_err(String::from)
}
#[tauri::command]
pub async fn check_local_account(
    rig: App<'_>,
    address: String,
    password: String,
) -> Result<(), String> {
    let root = rig.root.clone();
    let password = Zeroizing::new(password);
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = BUSY.try_lock().ok().context("Busy")?;
        verify(&open(&root)?, &address, &password)
    })
    .await
    .map_err(|_| FAILED)?
    .map_err(|_| FAILED.into())
}
fn rotate(db: &mut Connection, address: &str, current: &str, new: &str) -> Result<()> {
    ensure!(current != new, "Password unchanged");
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let Reply::Sealed((salt, nonce, sealed)) = call(Request::Rotate(
        record(&tx, address)?,
        address.into(),
        Secret::new(current),
        Secret::new(new),
    ))?
    else {
        anyhow::bail!("Rotation failed")
    };
    ensure!(
        tx.execute(
            "UPDATE accounts SET salt=?1,nonce=?2,sealed=?3 WHERE address=?4 AND version=1",
            params![salt.as_slice(), nonce.as_slice(), sealed, address]
        )? == 1,
        "Account not updated"
    );
    // Read back the actual row and check its derived address before committing.
    verify(&tx, address, new)?;
    tx.commit()?;
    Ok(())
}

#[tauri::command]
pub async fn change_local_password(
    rig: App<'_>,
    address: String,
    current: String,
    new_password: String,
) -> Result<(), String> {
    let root = rig.root.clone();
    let current = Zeroizing::new(current);
    let new_password = Zeroizing::new(new_password);
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = BUSY.try_lock().ok().context("Busy")?;
        rotate(&mut open(&root)?, &address, &current, &new_password)
    })
    .await
    .map_err(|_| FAILED)?
    .map_err(|_| FAILED.into())
}
#[cfg(test)]
mod tests {
    use super::*;
    const PUBLIC_VECTOR: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    const EXPECTED: &str = "mfcx1qpnfxw737dc8pmu8h5ge3tea4n8tp9fr07qr70fjk9e7ddp9a4uhy7av9w2";
    #[test]
    fn official_client_vector() {
        assert_eq!(address(&parse(PUBLIC_VECTOR).unwrap()).unwrap(), EXPECTED);
        assert!(parse(&PUBLIC_VECTOR.replace("about", "abandon")).is_err());
        assert!(parse("not a seed").is_err());
    }
    #[test]
    fn password_limits() {
        assert!(cipher("1234567", &[0; 16], LOCAL_MIN).is_err());
        assert!(cipher("        ", &[0; 16], LOCAL_MIN).is_err());
        assert!(backup::encode(&[0; 16], "12345678901").is_err());
    }
    #[test]
    fn password_change_is_atomic() {
        let root = std::env::temp_dir().join(format!(
            "mymfc-rotate-{}",
            hex::encode(random::<12>().unwrap())
        ));
        std::fs::create_dir(&root).unwrap();
        let old = "original fixture password";
        let new = "local-08";
        {
            let mut db = open(&root).unwrap();
            insert(&db, &parse(PUBLIC_VECTOR).unwrap(), EXPECTED, old).unwrap();
            let record = |db: &Connection| {
                db.query_row(
                    "SELECT hex(salt),hex(nonce),hex(sealed) FROM accounts",
                    [],
                    |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, String>(2)?,
                        ))
                    },
                )
                .unwrap()
            };
            let first = record(&db);
            assert!(rotate(&mut db, EXPECTED, old, old).is_err());
            assert!(rotate(&mut db, EXPECTED, "incorrect fixture", new).is_err());
            assert!(rotate(&mut db, EXPECTED, old, "short").is_err());
            db.execute_batch("CREATE TEMP TRIGGER damage AFTER UPDATE ON accounts BEGIN UPDATE accounts SET sealed=zeroblob(32) WHERE address=NEW.address; END;").unwrap();
            assert!(rotate(&mut db, EXPECTED, old, new).is_err());
            assert!(first == record(&db));
            db.execute_batch("DROP TRIGGER damage").unwrap();
            rotate(&mut db, EXPECTED, old, new).unwrap();
            let second = record(&db);
            assert!(first.0 != second.0 && first.1 != second.1 && first.2 != second.2);
        }
        {
            let db = open(&root).unwrap();
            assert!(verify(&db, EXPECTED, old).is_err());
            verify(&db, EXPECTED, new).unwrap();
        }
        std::fs::remove_file(root.join("wallet-v1.sqlite")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
    #[test]
    fn encrypted_roundtrip() {
        let root = std::env::temp_dir().join(format!(
            "mymfc-vault-test-{}",
            hex::encode(random::<12>().unwrap())
        ));
        std::fs::create_dir(&root).unwrap();
        let password = "temporary test only";
        let entropy = parse(PUBLIC_VECTOR).unwrap();
        {
            let db = open(&root).unwrap();
            assert!(insert(&db, &entropy, "invalid", password).is_err());
            insert(&db, &entropy, EXPECTED, password).unwrap();
            assert!(insert(&db, &entropy, EXPECTED, "a different password").is_err());
        }
        {
            let db = open(&root).unwrap();
            assert_eq!(list(&db).unwrap(), [EXPECTED]);
            verify(&db, EXPECTED, password).unwrap();
            assert!(verify(&db, EXPECTED, "incorrect test password").is_err());
            db.execute("UPDATE accounts SET sealed=zeroblob(length(sealed))", [])
                .unwrap();
            assert!(verify(&db, EXPECTED, password).is_err());
        }
        std::fs::remove_file(root.join("wallet-v1.sqlite")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
