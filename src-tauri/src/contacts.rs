use crate::{App, network, vault};
use rusqlite::{Connection, params};
use serde::Serialize;

#[derive(Serialize)]
pub struct Contact {
    name: String,
    address: String,
}

#[tauri::command]
pub fn wallet_contacts(
    rig: App,
    action: String,
    address: String,
    name: String,
) -> Result<Vec<Contact>, String> {
    let mut db = vault::open(&rig.root).map_err(|_| "Contact storage unavailable.")?;
    update(&mut db, &action, &address, name.trim()).map_err(String::from)
}

fn update(
    db: &mut Connection,
    action: &str,
    address: &str,
    name: &str,
) -> Result<Vec<Contact>, &'static str> {
    const ERROR: &str = "Could not update contacts.";
    let tx = db.transaction().map_err(|_| ERROR)?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS contacts(address TEXT PRIMARY KEY NOT NULL,name TEXT NOT NULL)",
    )
    .map_err(|_| ERROR)?;
    if action != "list" {
        network::account(address).map_err(|_| "Enter a valid Mainnet address.")?;
        if action != "remove"
            && (name.is_empty()
                || name.chars().count() > 48
                || name.chars().any(|c| {
                    c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                }))
        {
            return Err("Use a contact name of 1 to 48 plain characters.");
        }
        let count = match action {
            "add" => tx.execute(
                "INSERT INTO contacts(address,name) VALUES(?1,?2) ON CONFLICT(address) DO NOTHING",
                params![address, name],
            ),
            "rename" => tx.execute(
                "UPDATE contacts SET name=?2 WHERE address=?1",
                params![address, name],
            ),
            "remove" => tx.execute("DELETE FROM contacts WHERE address=?1", [address]),
            _ => return Err(ERROR),
        }
        .map_err(|_| ERROR)?;
        if count != 1 {
            return Err(if action == "add" {
                "Address already saved."
            } else {
                "Contact no longer exists."
            });
        }
    }
    let contacts = tx
        .prepare("SELECT name,address FROM contacts ORDER BY name COLLATE NOCASE,address")
        .map_err(|_| ERROR)?
        .query_map([], |r| {
            Ok(Contact {
                name: r.get(0)?,
                address: r.get(1)?,
            })
        })
        .map_err(|_| ERROR)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|_| ERROR)?;
    tx.commit().map_err(|_| ERROR)?;
    Ok(contacts)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn contact_lifecycle() {
        let mut db = Connection::open_in_memory().unwrap();
        let a = "mfcx1qpnfxw737dc8pmu8h5ge3tea4n8tp9fr07qr70fjk9e7ddp9a4uhy7av9w2";
        assert!(update(&mut db, "add", "invalid", "A").is_err());
        assert!(update(&mut db, "add", a, "a\u{202e}b").is_err());
        assert_eq!(update(&mut db, "add", a, "First").unwrap().len(), 1);
        assert!(update(&mut db, "add", a, "Other").is_err());
        assert_eq!(update(&mut db, "list", "", "").unwrap()[0].name, "First");
        assert_eq!(update(&mut db, "rename", a, "New").unwrap()[0].name, "New");
        assert!(update(&mut db, "remove", a, "").unwrap().is_empty());
    }
}
