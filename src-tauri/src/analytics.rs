use crate::storage::{Store, now};
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::{io::Write, path::Path};

fn window(period: &str) -> Result<(i64, i64)> {
    Ok(match period {
        "1h" => (3600, 30),
        "6h" => (21600, 120),
        "24h" => (86400, 600),
        "7d" => (604800, 3600),
        "30d" => (2592000, 14400),
        _ => anyhow::bail!("Unknown period"),
    })
}

impl Store {
    pub fn dashboard(&self, period: &str) -> Result<Value> {
        let (seconds, step) = window(period)?;
        let since = now() - seconds;
        // Read both panels from the same SQLite snapshot. Send additive
        // quantities so the UI can combine modes without averaging ratios.
        let tx = self.0.unchecked_transaction()?;
        let sessions = self.sessions_since(since)?;
        let energy = self.energy_bins(since, step)?;
        tx.commit()?;
        Ok(json!({"sessions":sessions,"energy":energy,"step":step}))
    }
    fn energy_bins(&self, since: i64, step: i64) -> Result<Vec<Value>> {
        let mut query = self.0.prepare(
            "SELECT (e.at / ?2) * ?2 AS bucket,
                    CASE WHEN substr(s.gpu,1,3) != 'CPU' THEN 'GPU'
                         WHEN instr(s.gpu,' + ') > 0 THEN 'Hybrid' ELSE 'CPU' END AS kind,
                    SUM(e.seconds), SUM(e.cpu * e.seconds), SUM(e.gpu * e.seconds),
                    SUM(e.hps * e.seconds)
             FROM energy e JOIN sessions s ON s.id=e.session
             WHERE e.at >= ?1 AND e.seconds > 0
             GROUP BY bucket, kind ORDER BY bucket, kind",
        )?;
        let bins = query
            .query_map([since, step], |r| {
                Ok(json!({
                    "at": r.get::<_,i64>(0)?, "mode":r.get::<_,String>(1)?,
                    "seconds": r.get::<_,f64>(2)?, "cpu":r.get::<_,f64>(3)?,
                    "gpu":r.get::<_,f64>(4)?, "hashes":r.get::<_,f64>(5)?
                }))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(bins)
    }
    pub fn analytics(&self, period: &str) -> Result<Value> {
        self.sessions_since(now() - window(period)?.0)
    }
    fn sessions_since(&self, since: i64) -> Result<Value> {
        // Aggregate independently so intervals are counted once even when
        // the session has more hashrate samples than power measurements.
        let mut query = self.0.prepare(
            "WITH readings AS (
                SELECT session, at, hps, temp, watts,
                       LAG(at) OVER w AS prev, LAG(hps) OVER w AS prior_rate
                FROM samples WHERE at >= ?1
                WINDOW w AS (PARTITION BY session ORDER BY at, rowid)
             ), intervals AS (
                SELECT *, CASE WHEN hps > 0 AND prior_rate > 0 AND at-prev BETWEEN 1 AND 15
                               THEN at-prev ELSE 0 END AS elapsed
                FROM readings WHERE hps IS NOT NULL
             ), rates AS (
                SELECT session, COUNT(hps) n, MIN(hps) low, AVG(hps) mean,
                       MAX(hps) high, MAX(temp) peak, AVG(watts) gpu,
                       SUM(elapsed) active, SUM(elapsed * CAST(hps AS REAL)) work,
                       SUM(CASE WHEN elapsed > 0 THEN
                         (SELECT COUNT(*) FROM local_blocks b WHERE b.session = i.session
                           AND b.at > i.prev AND b.at <= i.at)
                       ELSE 0 END) covered
                FROM intervals i GROUP BY session
             ), power AS (
                SELECT session, SUM(seconds) measured, SUM(cpu * seconds) package,
                       SUM(gpu * seconds) graphics, SUM(hps * seconds) hashes
                FROM energy WHERE at >= ?1 GROUP BY session
             )
             SELECT s.started, s.gpu, r.n, r.low, r.mean, r.high, r.peak, r.gpu,
                    p.measured, p.package, p.graphics, p.hashes,
                    (SELECT COUNT(*) FROM local_blocks WHERE session = s.id AND at >= ?1),
                    r.active, r.work, r.covered
             FROM rates r JOIN sessions s ON s.id = r.session
             LEFT JOIN power p ON p.session = s.id ORDER BY s.id DESC",
        )?;
        let rows = query
            .query_map([since], |r| {
                Ok(json!({
                    "start": r.get::<_, i64>(0)?,
                    "device": r.get::<_, String>(1)?,
                    "count": r.get::<_, i64>(2)?,
                    "min": r.get::<_, i64>(3)?,
                    "avg": r.get::<_, f64>(4)?,
                    "max": r.get::<_, i64>(5)?,
                    "peak": r.get::<_, Option<i64>>(6)?,
                    "gpu": r.get::<_, Option<f64>>(7)?,
                    "seconds": r.get::<_, Option<f64>>(8)?,
                    "package": r.get::<_, Option<f64>>(9)?,
                    "graphics": r.get::<_, Option<f64>>(10)?,
                    "hashes": r.get::<_, Option<f64>>(11)?,
                    "blocks": r.get::<_, i64>(12)?,
                    "active": r.get::<_, i64>(13)?,
                    "work": r.get::<_, f64>(14)?,
                    "covered": r.get::<_, i64>(15)?
                }))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(json!(rows))
    }
}

fn mode(label: &str) -> &'static str {
    if !label.starts_with("CPU") {
        "GPU"
    } else if label.contains(" + ") {
        "Hybrid"
    } else {
        "CPU"
    }
}

fn csv(rows: &Value, filter: &str) -> Result<String> {
    ensure!(
        matches!(filter, "All modes" | "CPU" | "GPU" | "Hybrid"),
        "Invalid mode"
    );
    let mut output = String::from(
        "session_start_unix,mode,samples,min_hps,avg_hps,max_hps,peak_gpu_c,avg_gpu_w,local_finds,active_s,estimated_hashes,covered_finds,metered_s,cpu_j,gpu_j,metered_hashes\r\n",
    );
    let mut count = 0;
    for row in rows
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("Invalid rows"))?
    {
        let kind = mode(row["device"].as_str().unwrap_or_default());
        if filter != "All modes" && filter != kind {
            continue;
        }
        // Only numeric fields and fixed mode names can enter a spreadsheet.
        let mut fields = Vec::new();
        for key in [
            "start", "mode", "count", "min", "avg", "max", "peak", "gpu", "blocks", "active",
            "work", "covered", "seconds", "package", "graphics", "hashes",
        ] {
            fields.push(if key == "mode" {
                kind.to_string()
            } else if let Value::Number(n) = &row[key] {
                n.to_string()
            } else {
                String::new()
            });
        }
        output.push_str(&fields.join(","));
        output.push_str("\r\n");
        count += 1;
    }
    ensure!(count > 0, "No matching sessions");
    Ok(output)
}

pub fn export(db: &Path, dir: &Path, period: &str, filter: &str) -> Result<String> {
    let store = Store(rusqlite::Connection::open_with_flags(
        db,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?);
    let body = csv(&store.analytics(period)?, filter)?;
    let stamp = now();
    for index in 0..100 {
        let name = format!(
            "MyMFC-{period}-{}-{stamp}-{index}.csv",
            filter.replace(' ', "-")
        );
        let path = dir.join(&name);
        match std::fs::File::create_new(&path) {
            Ok(mut file) => {
                if let Err(e) = file
                    .write_all(body.as_bytes())
                    .and_then(|_| file.sync_all())
                {
                    drop(file);
                    let _ = std::fs::remove_file(&path);
                    return Err(e.into());
                }
                return Ok(name);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    anyhow::bail!("No available filename")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Config, platform::Gpu};

    #[test]
    fn energy_bins_preserve_work_gaps_and_modes() {
        let db = Store::open(Path::new(":memory:")).unwrap();
        let cpu = db
            .start(
                &Config {
                    cpu: true,
                    ..Default::default()
                },
                &[],
            )
            .unwrap();
        let gpu = db.start(&Config::default(), &[Gpu::default()]).unwrap();
        for (id, at, seconds, w) in [
            (cpu, 61, 2, 20),
            (cpu, 66, 4, 50),
            (gpu, 65, 3, 100),
            (gpu, 180, 2, 110),
        ] {
            db.0.execute(
                "INSERT INTO energy VALUES(?1,?2,?3,?4,0,1000)",
                rusqlite::params![id, at, seconds, w],
            )
            .unwrap();
        }
        let bins = db.energy_bins(60, 60).unwrap();
        assert_eq!(bins.len(), 3);
        assert_eq!(
            bins[0],
            json!({"at":60,"mode":"CPU","seconds":6.,"cpu":240.,"gpu":0.,"hashes":6000.})
        );
        assert_eq!(bins[1]["mode"], "GPU");
        assert_eq!(bins[2]["at"], 180);
        assert_eq!(db.dashboard("7d").unwrap()["energy"], json!([]));
        assert!(db.dashboard("invalid").is_err());
    }

    #[test]
    fn upgrade_030_preserves_history_and_preferences() {
        use rusqlite::{Connection, OpenFlags};
        let dir =
            std::env::temp_dir().join(format!("mymfc-upgrade-{}-{}", std::process::id(), now()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("fixture.sqlite");
        let mut config = Config {
            cpu: true,
            threads: 2,
            ..Default::default()
        };
        config.smart.enabled = true;
        config.week.enabled = true;
        config.week.days[1] = Some(config.schedule.clone());
        {
            let mut db = Store::open(&path).unwrap();
            db.save(&config).unwrap();
            let id = db.start(&config, &[]).unwrap();
            db.sample(id, Some(321), None, 0).unwrap();
            db.found(id, now(), Some(321), Some(42)).unwrap();
            db.end(id, 1, "Stopped").unwrap();
            db.record("fixture", 52, "12345678901234567890", "2026")
                .unwrap();
            // Recreate the schema at 2490091 before reopening with 0.4.0.
            db.0.execute_batch("DROP TABLE energy; DROP INDEX blocks_session_time;")
                .unwrap();
        }
        for _ in 0..2 {
            let writer = Store::open(&path).unwrap();
            assert!(writer.config().unwrap() == config);
            assert_eq!(
                writer.rewards("fixture").unwrap()["total"],
                "12345678901234567890"
            );
            let reader = Store(
                Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap(),
            );
            let view = reader.dashboard("30d").unwrap();
            assert_eq!(view["sessions"].as_array().unwrap().len(), 1);
            assert_eq!(view["sessions"][0]["avg"], 321.);
            assert_eq!(view["sessions"][0]["blocks"], 1);
            assert!(view["sessions"][0]["seconds"].is_null());
            assert_eq!(view["energy"], json!([]));
        }
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn prunes_old_samples_and_power_together() {
        let mut db = Store::open(Path::new(":memory:")).unwrap();
        let id = db.start(&Config::default(), &[]).unwrap();
        for rate in [100, 200, 300] {
            db.sample_devices(id, Some(rate), &[], 0, &[], Some((30., 5.)))
                .unwrap();
        }
        for table in ["samples", "energy"] {
            db.0.execute(&format!("UPDATE {table} SET at=at-86400*(CASE hps WHEN 100 THEN 31 WHEN 200 THEN 29 ELSE 0 END)"),[]).unwrap();
        }
        db.prune().unwrap();
        let rows = db.sessions_since(0).unwrap();
        assert_eq!(rows[0]["count"], 2);
        assert_eq!(rows[0]["avg"], 250.);
        assert_eq!(rows[0]["seconds"], 10.);
        assert_eq!(db.analytics("7d").unwrap()[0]["count"], 1);
    }

    #[test]
    fn writes_separate_csv_files_from_read_only_history() {
        use std::fs;
        let dir =
            std::env::temp_dir().join(format!("mymfc-export-{}-{}", std::process::id(), now()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("test.sqlite");
        {
            let mut db = Store::open(&path).unwrap();
            let id = db
                .start(
                    &Config {
                        cpu: true,
                        ..Default::default()
                    },
                    &[],
                )
                .unwrap();
            db.sample_devices(id, Some(120), &[], 0, &[], None).unwrap();
        }
        let first = dir.join(export(&path, &dir, "24h", "CPU").unwrap());
        let second = dir.join(export(&path, &dir, "24h", "CPU").unwrap());
        assert_ne!(first, second);
        assert!(
            fs::read_to_string(&first)
                .unwrap()
                .contains(",CPU,1,120,120.0,120,")
        );
        assert!(export(&path, &dir, "../", "CPU").is_err());
        for file in [first, second, path] {
            fs::remove_file(file).unwrap();
        }
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn gaps_and_unobserved_finds_are_excluded() {
        let db = Store::open(Path::new(":memory:")).unwrap();
        let id = db.start(&Config::default(), &[]).unwrap();
        let start = now() - 100;
        for (offset, rate) in [
            (0, Some(100)),
            (5, Some(200)),
            (10, None),
            (15, Some(200)),
            (40, Some(300)),
            (46, Some(100)),
        ] {
            db.0.execute(
                "INSERT INTO samples VALUES(?1,?2,?3,NULL,NULL)",
                rusqlite::params![id, start + offset, rate],
            )
            .unwrap();
        }
        for offset in [5, 10, 30, 46] {
            db.found(id, start + offset, None, None).unwrap();
        }
        let rows = db.analytics("1h").unwrap();
        assert_eq!(rows[0]["active"], 11);
        assert_eq!(rows[0]["work"], 1600.);
        assert_eq!(rows[0]["blocks"], 4);
        assert_eq!(rows[0]["covered"], 2);
    }

    #[test]
    fn export_limits_fields_and_filters_modes() {
        let rows = json!([{"start":42,"device":"CPU · 1 threads + GPU =unsafe","avg":12,"address":"private"},{"start":55,"device":"GPU 0"}]);
        let result = csv(&rows, "Hybrid").unwrap();
        assert_eq!(result.lines().count(), 2);
        assert_eq!(result.lines().nth(1).unwrap(), "42,Hybrid,,,12,,,,,,,,,,,");
        assert!(!result.contains("private"));
        assert!(csv(&rows, "CPU").is_err());
        assert!(csv(&rows, "../").is_err());
    }
    #[test]
    fn requires_all_selected_gpu_readings() {
        let mut db = Store::open(Path::new(":memory:")).unwrap();
        let cards = [
            Gpu {
                watts: Some(110.),
                ..Default::default()
            },
            Gpu::default(),
        ];
        let id = db.start(&Config::default(), &cards).unwrap();
        db.sample_devices(id, Some(100), &cards, 0, &[], Some((20., 5.)))
            .unwrap();
        assert!(db.analytics("1h").unwrap()[0]["seconds"].is_null());
        let id = db
            .start(
                &Config {
                    cpu: true,
                    ..Default::default()
                },
                &[],
            )
            .unwrap();
        db.sample_devices(id, Some(100), &[], 0, &[], Some((20., 5.)))
            .unwrap();
        let rows = db.analytics("1h").unwrap();
        assert_eq!(rows[0]["graphics"], 0.);
        assert_eq!(rows[0]["package"], 100.);
    }

    #[test]
    fn separates_missing_energy_and_periods() {
        let mut db = Store::open(Path::new(":memory:")).unwrap();
        let g = [Gpu {
            watts: Some(100.),
            ..Default::default()
        }];
        let id = db.start(&Config::default(), &g).unwrap();
        db.sample_devices(id, Some(100), &g, 0, &[], None).unwrap();
        assert!(db.analytics("1h").unwrap()[0]["seconds"].is_null());
        db.sample_devices(id, Some(200), &g, 0, &[], Some((30., 5.)))
            .unwrap();
        let a = db.analytics("1h").unwrap();
        assert_eq!(a[0]["avg"], 150.);
        assert_eq!(a[0]["package"], 150.);
        assert_eq!(a[0]["graphics"], 500.);
        assert_eq!(a[0]["hashes"], 1000.);
        db.0.execute("UPDATE samples SET at=at-4000", []).unwrap();
        assert_eq!(db.analytics("1h").unwrap(), json!([]));
        assert_eq!(db.analytics("6h").unwrap()[0]["count"], 2);
        assert!(db.analytics("unknown").is_err());
    }
}
