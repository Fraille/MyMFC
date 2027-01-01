use crate::{Config, platform::Gpu};
use anyhow::{Result, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
pub struct Store(pub Connection);
impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let c = crate::platform::database(path, false)?;
        let version: u32 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        ensure!(version <= 2, "Unsupported database version");
        if version == 0 {
            c.execute_batch(include_str!("schema.sql"))?;
        }
        if version < 2 {
            c.execute_batch("BEGIN; CREATE TABLE rewards(address TEXT NOT NULL, block INTEGER NOT NULL, amount TEXT NOT NULL, time TEXT NOT NULL, observed INTEGER NOT NULL, PRIMARY KEY(address,block)); PRAGMA user_version=2; COMMIT;")?;
        }
        c.execute_batch("PRAGMA foreign_keys=ON; UPDATE sessions SET outcome='Interrupted' WHERE outcome='Active';")?;
        // Keep the original settings JSON readable by the UI preview.
        c.execute_batch("CREATE TABLE IF NOT EXISTS mining_preferences(id INTEGER PRIMARY KEY CHECK(id=1),cpu INTEGER NOT NULL,threads INTEGER NOT NULL,schedule TEXT NOT NULL);")?;
        c.execute_batch(
            "CREATE TABLE IF NOT EXISTS notifications(id INTEGER PRIMARY KEY CHECK(id=1),settings TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS network_notices(id TEXT PRIMARY KEY, updated INTEGER NOT NULL);
            CREATE TABLE IF NOT EXISTS wallet_watch(address TEXT PRIMARY KEY NOT NULL);
 CREATE TABLE IF NOT EXISTS energy(session INTEGER REFERENCES sessions(id) ON DELETE CASCADE,at INTEGER NOT NULL,seconds REAL NOT NULL,cpu REAL NOT NULL,gpu REAL NOT NULL,hps INTEGER NOT NULL);
 CREATE INDEX IF NOT EXISTS energy_at ON energy(at);
 CREATE TABLE IF NOT EXISTS device_settings(id INTEGER PRIMARY KEY CHECK(id=1), settings TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS worker_stats(session INTEGER NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,device TEXT NOT NULL,label TEXT NOT NULL,total INTEGER NOT NULL,n INTEGER NOT NULL,peak INTEGER,PRIMARY KEY(session,device));
            CREATE TABLE IF NOT EXISTS weekly_schedule(id INTEGER PRIMARY KEY CHECK(id=1),settings TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS smart_policy(id INTEGER PRIMARY KEY CHECK(id=1),settings TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS local_blocks(
            session INTEGER NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
            at INTEGER NOT NULL, hps INTEGER, height INTEGER);
            CREATE INDEX IF NOT EXISTS local_blocks_at ON local_blocks(at);
            CREATE INDEX IF NOT EXISTS blocks_session ON local_blocks(session);
            CREATE INDEX IF NOT EXISTS blocks_session_time ON local_blocks(session,at);
            CREATE TRIGGER IF NOT EXISTS checkpoint_block AFTER INSERT ON local_blocks
            BEGIN
              UPDATE sessions SET updated=max(updated,NEW.at),
                blocks=max(blocks,(SELECT count(*) FROM local_blocks WHERE session=NEW.session))
                WHERE id=NEW.session;
            END;",
        )?;
        let s = Self(c);
        s.prune()?;
        Ok(s)
    }
    pub fn prune(&self) -> Result<()> {
        self.0.execute(
            "DELETE FROM rewards WHERE observed<?1",
            [now() - 365 * 86400],
        )?;
        self.0
            .execute("DELETE FROM samples WHERE at < ?1", [now() - 30 * 86400])?;
        self.0
            .execute("DELETE FROM energy WHERE at<?1", [now() - 30 * 86400])?;
        self.0.execute(
            "DELETE FROM sessions WHERE started < ?1 AND outcome!='Active'",
            [now() - 365 * 86400],
        )?;
        Ok(())
    }
    pub fn config(&self) -> Result<Config> {
        let raw: Option<String> = self
            .0
            .query_row("SELECT settings FROM config WHERE id=1", [], |r| r.get(0))
            .optional()?;
        let mut c: Config = raw
            .map(|s| serde_json::from_str(&s))
            .transpose()?
            .unwrap_or_default();
        if let Some((cpu, threads, schedule)) = self
            .0
            .query_row(
                "SELECT cpu,threads,schedule FROM mining_preferences WHERE id=1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?)),
            )
            .optional()?
        {
            c.cpu = cpu;
            c.threads = threads;
            c.schedule = serde_json::from_str(&schedule)?;
        }
        if let Some(raw) = self
            .0
            .query_row("SELECT settings FROM smart_policy WHERE id=1", [], |r| {
                r.get::<_, String>(0)
            })
            .optional()?
        {
            c.smart = serde_json::from_str(&raw)?;
        }
        if let Some(raw) = self
            .0
            .query_row("SELECT settings FROM weekly_schedule WHERE id=1", [], |r| {
                r.get::<_, String>(0)
            })
            .optional()?
        {
            c.week = serde_json::from_str(&raw)?;
        }
        if let Some(raw) = self
            .0
            .query_row("SELECT settings FROM device_settings WHERE id=1", [], |r| {
                r.get::<_, String>(0)
            })
            .optional()?
        {
            c.devices = serde_json::from_str(&raw)?;
        }
        Config::validate(&c)?;
        Ok(c)
    }
    pub fn save(&self, c: &Config) -> Result<()> {
        c.validate()?;
        let t = self.0.unchecked_transaction()?;
        let mut legacy = serde_json::to_value(c)?;
        for field in ["cpu", "threads", "schedule", "smart", "week", "devices"] {
            legacy.as_object_mut().unwrap().remove(field);
        }
        t.execute(
            "INSERT OR REPLACE INTO config VALUES(1,?1)",
            [legacy.to_string()],
        )?;
        t.execute(
            "INSERT OR REPLACE INTO mining_preferences VALUES(1,?1,?2,?3)",
            params![c.cpu, c.threads, serde_json::to_string(&c.schedule)?],
        )?;
        t.execute(
            "INSERT OR REPLACE INTO smart_policy VALUES(1,?1)",
            [serde_json::to_string(&c.smart)?],
        )?;
        t.execute(
            "INSERT OR REPLACE INTO weekly_schedule VALUES(1,?1)",
            [serde_json::to_string(&c.week)?],
        )?;
        t.execute(
            "INSERT OR REPLACE INTO device_settings VALUES(1,?1)",
            [serde_json::to_string(&c.devices)?],
        )?;
        t.commit()?;
        Ok(())
    }
    pub fn start(&self, c: &Config, cards: &[Gpu]) -> Result<i64> {
        self.prune()?;
        let label = c
            .uses_cpu()
            .then(|| format!("CPU · {} threads", c.threads))
            .into_iter()
            .chain(
                cards
                    .iter()
                    .map(|g| format!("GPU {} · {}", g.index, g.name)),
            )
            .collect::<Vec<_>>()
            .join(" + ");
        self.0.execute(
            "INSERT INTO sessions(started,updated,address,gpu) VALUES(?1,?1,?2,?3)",
            params![now(), c.address, label],
        )?;
        Ok(self.0.last_insert_rowid())
    }
    pub fn sample(
        &mut self,
        id: i64,
        hps: Option<u64>,
        g: Option<&Gpu>,
        blocks: u32,
    ) -> Result<()> {
        self.sample_devices(
            id,
            hps,
            g.map_or(&[][..], std::slice::from_ref),
            blocks,
            &[],
            None,
        )
    }
    pub fn sample_devices(
        &mut self,
        id: i64,
        hps: Option<u64>,
        cards: &[Gpu],
        blocks: u32,
        workers: &[crate::mining::Reading],
        energy: Option<(f64, f64)>,
    ) -> Result<()> {
        let temp = cards.iter().filter_map(|g| g.temp).max();
        let watts = if cards.is_empty() {
            None
        } else {
            cards.iter().map(|g| g.watts).sum::<Option<f64>>()
        };
        let hps = hps.map(i64::try_from).transpose()?;
        let t = self.0.transaction()?;
        if let (Some((cpu, seconds)), Some(rate), Some(gpu)) =
            (energy, hps, if cards.is_empty() { Some(0.) } else { watts })
        {
            t.execute(
                "INSERT INTO energy VALUES(?1,?2,?3,?4,?5,?6)",
                params![id, now(), seconds, cpu, gpu, rate],
            )?;
        }
        for w in workers {
            let card = cards.iter().find(|g| g.uuid == w.id);
            let label =
                card.map_or_else(|| "CPU".into(), |g| format!("GPU {} · {}", g.index, g.name));
            t.execute("INSERT INTO worker_stats VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT(session,device) DO UPDATE SET total=total+excluded.total,n=n+excluded.n,peak=max(ifnull(peak,0),ifnull(excluded.peak,0))",params![id,w.id,label,i64::try_from(w.rate.unwrap_or_default())?,w.rate.is_some(),card.and_then(|g|g.temp)])?;
        }
        t.execute(
            "INSERT INTO samples VALUES(?1,?2,?3,?4,?5)",
            params![id, now(), hps, temp, watts],
        )?;
        t.execute("UPDATE sessions SET updated=max(updated,?2),blocks=max(blocks,?3),total=total+?4,n=n+?5,peak=max(peak,?6) WHERE id=?1",params![id,now(),blocks,hps.unwrap_or_default(),hps.is_some(),temp.unwrap_or_default()])?;
        t.commit()?;
        Ok(())
    }
    pub fn end(&self, id: i64, blocks: u32, outcome: &str) -> Result<()> {
        self.0.execute(
            "UPDATE sessions SET updated=max(updated,?2),blocks=max(blocks,?3),outcome=?4 WHERE id=?1",
            params![id, now(), blocks, outcome],
        )?;
        Ok(())
    }
    pub fn known(&self, address: &str, block: i64) -> Result<bool> {
        Ok(self.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM rewards WHERE address=?1 AND block=?2)",
            params![address, block],
            |r| r.get(0),
        )?)
    }
    pub fn record(&self, address: &str, block: i64, amount: &str, time: &str) -> Result<()> {
        amount.parse::<u128>()?;
        self.0.execute(
            "INSERT OR IGNORE INTO rewards VALUES(?1,?2,?3,?4,?5)",
            params![address, block, amount, time, now()],
        )?;
        Ok(())
    }
    pub fn rewards(&self, address: &str) -> Result<Value> {
        let mut stmt = self.0.prepare(
            "SELECT block,amount,time FROM rewards WHERE address=?1 ORDER BY block DESC",
        )?;
        let mut rows = stmt.query([address])?;
        let mut total = 0u128;
        let mut recent = Vec::new();
        while let Some(row) = rows.next()? {
            let value: String = row.get(1)?;
            total = total
                .checked_add(value.parse()?)
                .ok_or_else(|| anyhow::anyhow!("Amount overflow"))?;
            if recent.len() < 200 {
                recent.push(json!({"block":row.get::<_,i64>(0)?,"amount":value,"time":row.get::<_,String>(2)?}));
            }
        }
        Ok(json!({"total":total.to_string(),"recent":recent}))
    }
    pub fn found(&self, id: i64, at: i64, rate: Option<u64>, height: Option<u64>) -> Result<()> {
        self.0.execute(
            "INSERT INTO local_blocks(session,at,hps,height) VALUES(?1,?2,?3,?4)",
            params![
                id,
                at,
                rate.map(i64::try_from).transpose()?,
                height.map(i64::try_from).transpose()?
            ],
        )?;
        Ok(())
    }
    pub fn history(&self) -> Result<Value> {
        let mut sessions=self.0.prepare("SELECT started,updated,blocks,total/nullif(n,0),peak,outcome,gpu,address,id FROM sessions ORDER BY id DESC LIMIT 200")?;
        let mut stats = self.0.prepare(
            "SELECT label,total/nullif(n,0),peak FROM worker_stats WHERE session=?1 ORDER BY label",
        )?;
        let rows=sessions.query_map([],|r|{let devices=stats.query_map([r.get::<_,i64>(8)?],|d|Ok(json!({"label":d.get::<_,String>(0)?,"rate":d.get::<_,Option<i64>>(1)?,"peak":d.get::<_,Option<u32>>(2)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;Ok(json!({"devices":devices,"start":r.get::<_,i64>(0)?,"end":r.get::<_,i64>(1)?,"blocks":r.get::<_,u32>(2)?,"rate":r.get::<_,Option<i64>>(3)?,"peak":r.get::<_,u32>(4)?,"outcome":r.get::<_,String>(5)?,"gpu":r.get::<_,String>(6)?,"address":r.get::<_,String>(7)?}))})?.collect::<rusqlite::Result<Vec<_>>>()?;
        let mut samples=self.0.prepare("SELECT at/60*60,CAST(avg(hps) AS INTEGER) FROM samples WHERE at>=?1 AND hps IS NOT NULL GROUP BY at/60 ORDER BY at/60")?;
        let points = samples
            .query_map([now() - 86400], |r| {
                Ok(json!({"at":r.get::<_,i64>(0)?,"hashrate":r.get::<_,i64>(1)?}))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut telemetry=self.0.prepare("SELECT at/60*60,avg(temp),avg(watts) FROM samples WHERE at>=?1 AND (temp IS NOT NULL OR watts IS NOT NULL) GROUP BY at/60 ORDER BY at/60")?;
        let sensors=telemetry.query_map([now()-86400],|r|Ok(json!({"at":r.get::<_,i64>(0)?,"temp":r.get::<_,Option<f64>>(1)?,"watts":r.get::<_,Option<f64>>(2)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let mut query=self.0.prepare("SELECT b.at,b.height,b.hps,r.amount FROM local_blocks b JOIN sessions s ON s.id=b.session LEFT JOIN rewards r ON r.address=s.address AND r.block=b.height+10 WHERE b.at>=?1 ORDER BY b.at DESC")?;
        let found=query.query_map([now()-86400],|r|Ok(json!({"at":r.get::<_,i64>(0)?,"height":r.get::<_,Option<i64>>(1)?,"rate":r.get::<_,Option<i64>>(2)?,"matchAmount":r.get::<_,Option<String>>(3)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(json!({"rows":rows,"points":points,"sensors":sensors,"found":found}))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unique_exact_rewards() {
        let s = Store::open(Path::new(":memory:")).unwrap();
        for block in [10, 10, 11] {
            s.record("a", block, "10000000000000000001", "2026")
                .unwrap()
        }
        assert_eq!(s.rewards("a").unwrap()["total"], "20000000000000000002");
        assert_eq!(s.rewards("b").unwrap()["total"], "0");
    }
    #[test]
    fn legacy_and_cpu_settings() {
        let mut s = Store::open(Path::new(":memory:")).unwrap();
        s.0.execute(
            "INSERT INTO config VALUES(1,?1)",
            [r#"{"gpu":"","address":"","load":25,"limit":82,"tray":false,"refresh":30}"#],
        )
        .unwrap();
        let mut c = s.config().unwrap();
        assert!(!c.cpu && !c.schedule.enabled && c.workload() == 25);
        c.cpu = true;
        assert!(!c.week.enabled);
        c.week.enabled = true;
        c.week.days[6] = Some(c.schedule.clone());
        c.smart.enabled = true;
        c.threads = 2;
        c.schedule.enabled = true;
        s.save(&c).unwrap();
        let legacy: String =
            s.0.query_row("SELECT settings FROM config", [], |r| r.get(0))
                .unwrap();
        let old: Value = serde_json::from_str(&legacy).unwrap();
        assert_eq!(old.as_object().unwrap().len(), 6);
        assert!(old.get("cpu").is_none());
        assert!(s.config().unwrap() == c);
        assert_eq!(c.workload(), 2);
        let id = s.start(&c, &[]).unwrap();
        s.sample(id, Some(55), None, 0).unwrap();
        assert_eq!(s.history().unwrap()["rows"][0]["gpu"], "CPU · 2 threads");
    }
    #[test]
    fn block_observations() {
        let mut s = Store::open(Path::new(":memory:")).unwrap();
        let c = Config::default();
        let g = Gpu {
            temp: Some(57),
            watts: Some(103.5),
            ..Default::default()
        };
        let id = s.start(&c, std::slice::from_ref(&g)).unwrap();
        s.sample(id, Some(123), Some(&g), 1).unwrap();
        s.found(id, now(), Some(123), Some(50)).unwrap();
        s.record("other", 60, "100", "date").unwrap();
        let history = s.history().unwrap();
        assert_eq!(history["sensors"][0]["watts"], 103.5);
        assert!(history["found"][0]["matchAmount"].is_null());
        s.record("", 60, "100", "date").unwrap();
        assert_eq!(s.history().unwrap()["found"][0]["matchAmount"], "100");
    }
    #[test]
    fn interrupt_keeps_last_observation_without_resuming() {
        let path = std::env::temp_dir().join(format!(
            "mymfc-interrupt-{}-{}.sqlite",
            std::process::id(),
            now()
        ));
        {
            let s = Store::open(&path).unwrap();
            let id = s.start(&Config::default(), &[]).unwrap();
            s.found(id, now(), Some(42), None).unwrap();
        }
        let history = Store::open(&path).unwrap().history().unwrap();
        assert_eq!(history["rows"][0]["outcome"], "Interrupted");
        assert_eq!(history["rows"][0]["blocks"], 1);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn sqlite_roundtrip() {
        let mut s = Store::open(Path::new(":memory:")).unwrap();
        let c = Config::default();
        s.save(&c).unwrap();
        assert_eq!(s.config().unwrap().load, c.load);
        let g = Gpu::default();
        let id = s.start(&c, std::slice::from_ref(&g)).unwrap();
        for h in [Some(10), None, Some(20)] {
            s.sample(id, h, Some(&g), 1).unwrap();
        }
        s.end(id, 1, "Stopped").unwrap();
        assert_eq!(s.history().unwrap()["rows"][0]["rate"], 15);
    }
}
