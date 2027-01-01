use super::Gpu;
use anyhow::{Result, bail, ensure};
use std::{
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
pub(super) fn parse(line: &str) -> Option<Gpu> {
    let f: Vec<_> = line.split(',').map(str::trim).collect();
    if f.len() != 10 || !f[1].starts_with("GPU-") {
        return None;
    }
    Some(Gpu {
        index: f[0].parse().ok()?,
        uuid: f[1].into(),
        name: f[2].into(),
        temp: f[3].parse().ok(),
        watts: f[4].parse().ok(),
        usage: f[5].parse().ok(),
        used: f[6].parse().ok(),
        total: f[7].parse().ok(),
        driver: f[8].into(),
        compute: f[9].into(),
    })
}
pub(super) fn query(cmd: &mut Command) -> Result<Vec<Gpu>> {
    let mut child = cmd
        .args([
            "--query-gpu=index,uuid,name,temperature.gpu,power.draw,utilization.gpu,memory.used,memory.total,driver_version,compute_cap",
            "--format=csv,noheader,nounits",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| anyhow::anyhow!("Cannot start NVIDIA driver utility: {error}"))?;
    let start = Instant::now();
    while child.try_wait()?.is_none() {
        if start.elapsed() > Duration::from_secs(4) {
            let _ = child.kill();
            let _ = child.wait();
            bail!("GPU monitor timed out")
        }
        thread::sleep(Duration::from_millis(20));
    }
    let out = child.wait_with_output()?;
    let cards: Vec<_> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(parse)
        .collect();
    ensure!(
        out.status.success() && !cards.is_empty(),
        "No NVIDIA GPU detected"
    );
    Ok(cards)
}
