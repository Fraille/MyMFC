use crate::{
    Config, Rig, network,
    platform::{self, Gpu, Job},
    recovery::{self, Fault, Watchdog},
    storage::now,
};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    fs,
    io::{BufRead, BufReader, Read},
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Arc, atomic::Ordering},
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Default, Serialize, PartialEq, Debug)]
pub enum Phase {
    #[default]
    Idle,
    Preparing,
    Synchronizing,
    Recovering,
    Starting,
    Mining,
    Stopping,
    Error,
}
#[derive(Serialize, Default)]
pub struct Live {
    pub phase: Phase,
    pub diagnosis: Option<String>,
    pub attempts: usize,
    pub retry_in: Option<u64>,
    pub started: i64,
    pub blocks: u32,
    pub rate: Option<u64>,
    pub height: Option<u64>,
    pub target: Option<u64>,
    pub last_head_change: Option<i64>,
    pub peers: Option<u64>,
    pub node: Option<u32>,
    pub cuda: Option<u32>,
    pub error: Option<String>,
    pub logs: VecDeque<(i64, String)>,
    #[serde(skip)]
    cpu: bool,
    #[serde(skip)]
    sample: Option<(u32, u64, Instant)>,
}
impl Live {
    pub fn active(&self) -> bool {
        !matches!(self.phase, Phase::Idle | Phase::Error)
    }
    pub fn begin(&mut self, cpu: bool) -> Result<()> {
        ensure!(!self.active(), "A session is already running");
        *self = Self {
            phase: Phase::Preparing,
            cpu,
            started: now(),
            ..Self::default()
        };
        self.log("Checking mining components".into());
        Ok(())
    }
    pub fn log(&mut self, line: String) {
        if self.logs.len() >= 250 {
            self.logs.pop_front();
        }
        self.logs.push_back((now(), line));
    }
    fn output(&mut self, line: &str, gpu: bool) {
        if gpu != self.cpu
            && let Some((load, rate)) = parse_rate(line, self.cpu)
        {
            self.sample = Some((load, rate, Instant::now()));
        }
        if !gpu && line.contains("Successfully mined block on top of:") {
            self.blocks += 1;
        }
        let lower = line.to_ascii_lowercase();
        if [
            "secret",
            "mnemonic",
            "password",
            "seed",
            "private key",
            "token=",
        ]
        .iter()
        .any(|s| lower.contains(s))
        {
            return;
        }
        self.log(format!(
            "{}  {}",
            if gpu { "CUDA" } else { "Node" },
            line.chars()
                .filter(|c| !c.is_control())
                .take(400)
                .collect::<String>()
        ));
    }
    pub fn finish(&mut self, error: Option<String>) {
        self.phase = if error.is_some() {
            Phase::Error
        } else {
            Phase::Idle
        };
        self.log(error.clone().unwrap_or_else(|| "Session stopped".into()));
        self.error = error;
        self.diagnosis = None;
        self.retry_in = None;
        self.node = None;
        self.cuda = None;
        self.rate = None;
        self.peers = None;
        self.height = None;
        self.last_head_change = None;
        self.target = None;
    }
}
fn parse_rate(line: &str, cpu: bool) -> Option<(u32, u64)> {
    if cpu {
        let (threads, hps) = line
            .strip_prefix("MFC_HASHRATE threads=")?
            .split_once(" hps=")?;
        return Some((threads.parse().ok()?, hps.parse().ok()?));
    }
    let parts = line.strip_prefix("MFC_CUDA_HASHRATE ")?;
    let (load, hps) = if let Some(s) = parts.strip_prefix("load=") {
        let (l, h) = s.split_once(' ')?;
        (l.parse().ok()?, h)
    } else {
        (100, parts)
    };
    Some((load, hps.strip_prefix("hps=")?.parse().ok()?))
}

trait Control {
    fn set(&mut self, load: u32) -> Result<()>;
}
struct Gate(PathBuf);
impl Control for Gate {
    fn set(&mut self, load: u32) -> Result<()> {
        if load == 0 {
            if let Err(e) = fs::remove_file(&self.0)
                && e.kind() != std::io::ErrorKind::NotFound
            {
                return Err(e.into());
            }
        } else {
            let tmp = self.0.with_extension("tmp");
            fs::write(&tmp, format!("{load}\n"))?;
            fs::rename(tmp, &self.0)?;
        }
        Ok(())
    }
}
impl Drop for Gate {
    fn drop(&mut self) {
        let _ = self.set(0);
    }
}
#[derive(Default)]
struct Sync {
    height: u64,
    target: u64,
    peers: u64,
    syncing: bool,
    verified: bool,
}
fn advance(l: &mut Live, gate: &mut impl Control, s: Sync, load: u32) -> Result<()> {
    if l.phase == Phase::Stopping {
        return gate.set(0);
    }
    if s.height > 0 && l.height.is_some_and(|h| h > 0 && s.height > h) {
        l.last_head_change = Some(now());
    }
    if s.height == 0 {
        l.last_head_change = None;
    }
    l.height = Some(s.height);
    l.peers = Some(s.peers);
    l.target = Some(s.target);
    let ready = s.verified
        && s.peers > 0
        && s.height > 0
        && !s.syncing
        && s.height.saturating_add(6) >= s.target;
    l.diagnosis = if s.height == 0 && s.target == 0 {
        Some("Waiting for local node RPC")
    } else if s.peers == 0 {
        Some("No peers connected. Waiting for the network")
    } else if s.syncing || s.height.saturating_add(6) < s.target {
        Some("Catching up with the chain")
    } else if !s.verified {
        Some("Waiting for a synced Mainnet reference")
    } else if s.height == 0 {
        Some("Waiting for the first block")
    } else {
        None
    }
    .map(str::to_owned);
    if !ready {
        gate.set(0)?;
        l.phase = Phase::Synchronizing;
        l.rate = None;
        l.sample = None;
    } else {
        if !matches!(l.phase, Phase::Starting | Phase::Mining) {
            l.sample = None;
        }
        gate.set(load)?;
        l.rate = l
            .sample
            .filter(|(v, _, at)| *v == load && at.elapsed().as_secs() < 12)
            .map(|(_, r, _)| r);
        l.phase = if l.rate.is_some_and(|r| r > 0) {
            Phase::Mining
        } else {
            l.diagnosis = Some(
                if l.rate == Some(0) {
                    "Worker reported zero hashrate"
                } else {
                    "Waiting for a fresh hashrate sample"
                }
                .into(),
            );
            Phase::Starting
        };
    }
    Ok(())
}

// The log identifies the parent, never the mined block itself.
fn mined_height(line: &str, node: &Node<'_>) -> Option<u64> {
    let parent = line
        .split_once("Successfully mined block on top of:")?
        .1
        .split_whitespace()
        .next()?;
    if parent.len() != 66
        || !parent
            .strip_prefix("0x")?
            .bytes()
            .all(|b| b.is_ascii_hexdigit())
    {
        return None;
    }
    let header = node.rpc("chain_getHeader", json!([parent])).ok()?;
    u64::from_str_radix(header["number"].as_str()?.strip_prefix("0x")?, 16)
        .ok()?
        .checked_add(1)
}
#[derive(Clone)]
struct LogSource {
    id: i64,
    endpoint: Option<String>,
}
fn drain(stream: impl Read + Send + 'static, rig: Arc<Rig>, source: LogSource, pid: u32) {
    thread::spawn(move || {
        for bytes in BufReader::new(stream).split(b'\n').map_while(Result::ok) {
            let mut l = rig.live.lock().unwrap();
            let active_pid = if source.endpoint.is_none() {
                l.cuda
            } else {
                l.node
            };
            if active_pid != Some(pid) || !l.active() {
                break;
            }
            let raw = String::from_utf8_lossy(&bytes);
            let before = l.blocks;
            l.output(raw.trim(), source.endpoint.is_none());
            if l.blocks != before
                && let Some(url) = &source.endpoint
            {
                let at = now();
                let rate = l.rate;
                drop(l);
                let height = mined_height(
                    &raw,
                    &Node {
                        url: url.clone(),
                        http: &rig.http,
                    },
                );
                let result = rig.store.lock().unwrap().found(source.id, at, rate, height);
                if result.is_err() {
                    rig.live
                        .lock()
                        .unwrap()
                        .log("Failed to save local block observation".into());
                }
            }
        }
    });
}
fn launch(job: &Job, cmd: &mut Command, rig: &Arc<Rig>, source: LogSource) -> Result<Child> {
    let mut child = job.spawn(cmd.stdout(Stdio::piped()).stderr(Stdio::piped()))?;
    let mut l = rig.live.lock().unwrap();
    if source.endpoint.is_none() {
        l.cuda = Some(child.id())
    } else {
        l.node = Some(child.id())
    }
    drain(
        child.stdout.take().unwrap(),
        rig.clone(),
        source.clone(),
        child.id(),
    );
    drain(
        child.stderr.take().unwrap(),
        rig.clone(),
        source,
        child.id(),
    );
    Ok(child)
}
fn node_key(job: &Job, bin: &Path, spec: &Path, data: &Path, rig: &Rig) -> Result<()> {
    let key = data.join("chains/mfcoin2-mainnet-mfc20/network/secret_ed25519");
    if !key.exists() {
        fs::create_dir_all(data)?;
        let mut c = job.spawn(
            Command::new(bin)
                .args(["key", "generate-node-key", "--chain"])
                .arg(spec)
                .arg("--base-path")
                .arg(data)
                .stdout(Stdio::null())
                .stderr(Stdio::null()),
        )?;
        let started = Instant::now();
        while c.try_wait()?.is_none() {
            ensure!(
                started.elapsed().as_secs() < 15 && !rig.cancelled(),
                "Node identity setup interrupted"
            );
            thread::sleep(Duration::from_millis(100));
        }
    }
    ensure!(
        key.is_file() && !key.is_symlink(),
        "Node network identity unavailable"
    );
    Ok(())
}

fn sensor(rig: &Rig, c: &Config) -> Result<Option<Gpu>> {
    if c.cpu {
        return Ok(None);
    }
    let hw = rig.hardware.lock().unwrap();
    ensure!(hw.0.elapsed().as_secs() < 8, "GPU monitor unresponsive");
    let g =
        hw.1.iter()
            .find(|g| g.uuid == c.gpu)
            .context("Selected GPU unavailable")?;
    ensure!(
        g.temp.context("GPU temperature unavailable")? < c.limit,
        "GPU reached the configured temperature limit"
    );
    ensure!(
        g.compute.parse::<f32>()? >= 7.5,
        "CUDA compute capability 7.5 or higher required"
    );
    Ok(Some(g.clone()))
}
struct Node<'a> {
    url: String,
    http: &'a reqwest::blocking::Client,
}
impl Node<'_> {
    fn rpc(&self, method: &str, params: Value) -> Result<Value> {
        let v = network::read(
            self.http
                .post(&self.url)
                .timeout(Duration::from_secs(2))
                .json(&json!({"jsonrpc":"2.0","method":method,"params":params,"id":1}))
                .send()?,
        )?;
        ensure!(!v["result"].is_null(), "RPC unavailable: {method}");
        Ok(v["result"].clone())
    }
    fn sync(&self) -> Result<Sync> {
        let health = self.rpc("system_health", json!([]))?;
        let header = self.rpc("chain_getHeader", json!([]))?;
        let height = u64::from_str_radix(
            header["number"]
                .as_str()
                .context("Missing height")?
                .trim_start_matches("0x"),
            16,
        )?;
        let sync = self.rpc("system_syncState", json!([]))?;
        Ok(Sync {
            height,
            target: sync["highestBlock"].as_u64().unwrap_or(height),
            peers: health["peers"].as_u64().context("Missing peer count")?,
            syncing: health["isSyncing"].as_bool().unwrap_or(true),
            verified: false,
        })
    }
}
trait Worker {
    fn alive(&mut self) -> Result<bool>;
    fn shutdown(&mut self, immediate: bool);
}
impl Worker for Child {
    fn alive(&mut self) -> Result<bool> {
        Ok(self.try_wait()?.is_none())
    }
    fn shutdown(&mut self, immediate: bool) {
        platform::stop(self, immediate)
    }
}
fn check_workers<W: Worker>(node: &mut W, cuda: Option<&mut W>) -> Result<()> {
    if !node.alive()? {
        return Err(Fault::NodeExit.into());
    }
    if let Some(gpu) = cuda
        && !gpu.alive()?
    {
        return Err(Fault::CudaExit.into());
    }
    Ok(())
}
fn stop_workers<W: Worker>(node: &mut W, cuda: Option<&mut W>, emergency: bool) {
    if let Some(gpu) = cuda {
        gpu.shutdown(true)
    }
    node.shutdown(emergency);
}

fn node_command(
    dir: &Path,
    data: &Path,
    port: &str,
    gate: &Path,
    config: &Config,
) -> Result<Command> {
    let mut cmd = Command::new(dir.join("mfc-node.exe"));
    cmd.current_dir(dir)
        .args(["--chain"])
        .arg(dir.join("chain-spec.raw.json"))
        .arg("--base-path")
        .arg(data)
        .args([
            "--rpc-port",
            port,
            "--rpc-methods",
            "safe",
            "--listen-addr",
            "/ip4/127.0.0.1/tcp/0",
            "--no-mdns",
            "--no-prometheus",
            "--no-telemetry",
            "--offchain-worker",
            "never",
            "--name",
            "MyMFC",
            "--validator",
            "--pow-mining-threads",
            &config.node_threads().to_string(),
            "--pow-payout-account",
            &network::account(&config.address)?,
            "--network-backend",
            "libp2p",
        ])
        .env_remove("MFCOIN_BENCHMARK_GATE")
        .env("MFCOIN_MINING_GATE", gate);
    Ok(cmd)
}
fn run(rig: &Arc<Rig>, config: &Config, id: i64) -> Result<()> {
    let dir = rig.components();
    let _locks = platform::verify(&dir)?;
    let job = Arc::new(Job::new()?);
    *rig.job.lock().unwrap() = Arc::downgrade(&job);
    let data = rig.root.join("node-data");
    let spec = dir.join("chain-spec.raw.json");
    let exe = dir.join("mfc-node.exe");
    let runtime = rig.root.join("runtime");
    fs::create_dir_all(&runtime)?;
    let mut gate = Gate(runtime.join(format!("ready-{id}")));
    gate.set(0)?;
    if rig.cancelled() {
        return Ok(());
    }
    node_key(&job, &exe, &spec, &data, rig)?;
    if rig.cancelled() {
        return Ok(());
    }
    let port = TcpListener::bind("127.0.0.1:0")?
        .local_addr()?
        .port()
        .to_string();
    let endpoint = Node {
        url: format!("http://127.0.0.1:{port}"),
        http: &rig.http,
    };
    let mut node = launch(
        &job,
        &mut node_command(&dir, &data, &port, &gate.0, config)?,
        rig,
        LogSource {
            id,
            endpoint: Some(endpoint.url.clone()),
        },
    )?;
    let mut cuda = None::<Child>;
    let mut remote = None;
    let mut last_check = Instant::now() - Duration::from_secs(60);
    let mut last_good = Instant::now();
    let mut sampled = None::<Instant>;
    let mut watchdog = Watchdog::default();
    let result = (|| -> Result<()> {
        while !rig.cancelled() {
            check_workers(&mut node, cuda.as_mut())?;
            sensor(rig, config)?;
            let sync = match endpoint.rpc("chain_getBlockHash", json!([0])) {
                Ok(hash) => {
                    ensure!(hash == network::GENESIS, "Unexpected Mainnet genesis");
                    endpoint.sync()
                }
                Err(e) => Err(e),
            };
            let mut state = match sync {
                Ok(s) => {
                    last_good = Instant::now();
                    s
                }
                Err(_) => {
                    if last_good.elapsed().as_secs() >= 60 {
                        return Err(Fault::Rpc.into());
                    }
                    Sync::default()
                }
            };
            if state.peers == 0 || state.syncing || state.height.saturating_add(6) < state.target {
                if remote.take().is_some() {
                    last_check = Instant::now() - Duration::from_secs(30);
                }
            } else {
                if last_check.elapsed().as_secs() >= 30 {
                    last_check = Instant::now();
                    remote = network::head(&rig.http).ok();
                    if remote.is_none() {
                        rig.live
                            .lock()
                            .unwrap()
                            .log("Waiting for a synced public Mainnet reference".into());
                    }
                }
                if let Some(h) = remote {
                    state.target = state.target.max(h);
                    state.verified = true;
                    if !config.cpu
                        && state.height.saturating_add(6) >= state.target
                        && cuda.is_none()
                        && !rig.cancelled()
                    {
                        cuda = Some(launch(
                            &job,
                            Command::new(dir.join("MFCCudaMiner.exe"))
                                .current_dir(&runtime)
                                .env("CUDA_VISIBLE_DEVICES", &config.gpu)
                                .args(["--device", "0", "--rpc", &endpoint.url, "--gate"])
                                .arg(gate.0.file_name().unwrap()),
                            rig,
                            LogSource { id, endpoint: None },
                        )?);
                    }
                }
            }
            if rig.cancelled() {
                break;
            }
            let gpu = sensor(rig, config)?;
            let workload = rig.config.lock().unwrap().workload();
            watchdog.progress(
                Instant::now(),
                state.height,
                state.peers > 0 && state.height.saturating_add(6) < state.target,
            )?;
            let (rate, blocks, enabled) = {
                let mut l = rig.live.lock().unwrap();
                advance(&mut l, &mut gate, state, workload)?;
                (
                    l.rate,
                    l.blocks,
                    matches!(l.phase, Phase::Starting | Phase::Mining),
                )
            };
            watchdog.rate(Instant::now(), enabled, rate)?;
            if sampled.is_none_or(|at| at.elapsed().as_secs() >= 5) {
                rig.store
                    .lock()
                    .unwrap()
                    .sample(id, rate, gpu.as_ref(), blocks)?;
                sampled = Some(Instant::now());
            }
            for _ in 0..10 {
                if rig.cancelled() {
                    break;
                }
                thread::sleep(Duration::from_millis(100));
            }
        }
        Ok(())
    })();
    let gate_result = gate.set(0);
    stop_workers(
        &mut node,
        cuda.as_mut(),
        rig.emergency.load(Ordering::Acquire) || gate_result.is_err(),
    );
    gate_result.context("Could not disable the mining gate")?;
    result
}

pub fn supervise(rig: &Arc<Rig>, config: Config) -> Result<()> {
    let gpu = sensor(rig, &config)?;
    let id = rig.store.lock().unwrap().start(&config, gpu.as_ref())?;
    let cancelled = || {
        rig.cancelled()
            || rig.exiting.load(Ordering::Acquire)
            || rig.thermal.load(Ordering::Acquire)
            || rig.emergency.load(Ordering::Acquire)
    };
    let result = recovery::recover(
        cancelled,
        || {
            sensor(rig, &config)?;
            run(rig, &config, id)
        },
        |fault, attempt, delay| {
            let blocks = {
                let mut l = rig.live.lock().unwrap();
                if cancelled() {
                    return Ok(());
                }
                l.phase = Phase::Recovering;
                l.sample = None;
                l.rate = None;
                l.height = None;
                l.peers = None;
                l.target = None;
                l.last_head_change = None;
                l.node = None;
                l.cuda = None;
                l.attempts = attempt;
                l.retry_in = Some(delay);
                l.diagnosis = Some(fault.to_string());
                l.log(format!(
                    "{fault}. Recovery {attempt}/{} in {delay}s",
                    recovery::DELAYS.len()
                ));
                l.blocks
            };
            rig.store.lock().unwrap().sample(id, None, None, blocks)?;
            let started = Instant::now();
            while !cancelled() {
                let remaining = delay.saturating_sub(started.elapsed().as_secs());
                if remaining == 0 {
                    break;
                }
                rig.live.lock().unwrap().retry_in = Some(remaining);
                thread::sleep(Duration::from_millis(100));
            }
            let mut l = rig.live.lock().unwrap();
            l.retry_in = None;
            if !cancelled() {
                l.phase = Phase::Preparing;
                l.diagnosis = None;
                l.log("Rechecking components and restarting the local node".into());
            }
            Ok(())
        },
    );
    let blocks = rig.live.lock().unwrap().blocks;
    let outcome = if rig.thermal.load(Ordering::Acquire) {
        "Safety stop"
    } else if rig.emergency.load(Ordering::Acquire) {
        "Emergency stop"
    } else if rig.cancelled() {
        "Stopped"
    } else if result.is_err() {
        "Error"
    } else {
        "Finished"
    };
    rig.store.lock().unwrap().end(id, blocks, outcome)?;
    if !rig.cancelled() {
        result?
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reconnect_requires_verification_and_fresh_positive_rate() {
        let mut l = Live::default();
        l.begin(false).unwrap();
        let mut gate = Fake::default();
        let state = |peers, verified| Sync {
            height: 101,
            target: 102,
            peers,
            verified,
            syncing: false,
        };
        advance(&mut l, &mut gate, state(2, true), 50).unwrap();
        l.output("MFC_CUDA_HASHRATE load=50 hps=0", true);
        advance(&mut l, &mut gate, state(2, true), 50).unwrap();
        assert_eq!(l.phase, Phase::Starting);
        assert!(l.diagnosis.as_ref().unwrap().contains("zero"));
        advance(&mut l, &mut gate, state(0, true), 50).unwrap();
        l.output("MFC_CUDA_HASHRATE load=50 hps=100", true);
        advance(&mut l, &mut gate, state(2, false), 50).unwrap();
        advance(&mut l, &mut gate, state(2, true), 50).unwrap();
        assert_eq!(l.rate, None);
        l.output("MFC_CUDA_HASHRATE load=50 hps=200", true);
        advance(&mut l, &mut gate, state(2, true), 50).unwrap();
        assert_eq!(l.rate, Some(200));
        assert!(l.diagnosis.is_none());
        assert_eq!(gate.0, [50, 50, 0, 0, 50, 50]);
    }
    #[derive(Default)]
    struct Fake(Vec<u32>);
    struct FakeChild {
        running: bool,
        forced: bool,
    }
    impl Worker for FakeChild {
        fn alive(&mut self) -> Result<bool> {
            Ok(self.running)
        }
        fn shutdown(&mut self, immediate: bool) {
            self.running = false;
            self.forced = immediate
        }
    }
    #[test]
    fn shutdown_and_crash() {
        let fake = || FakeChild {
            running: true,
            forced: false,
        };
        let mut node = fake();
        let mut cuda = fake();
        check_workers(&mut node, Some(&mut cuda)).unwrap();
        stop_workers(&mut node, Some(&mut cuda), false);
        assert!(!node.running && !node.forced && cuda.forced && !cuda.running);
        node = fake();
        assert!(check_workers(&mut node, Some(&mut cuda)).is_err());
        stop_workers(&mut node, None, true);
        assert!(node.forced && !node.running);
    }
    impl Control for Fake {
        fn set(&mut self, l: u32) -> Result<()> {
            self.0.push(l);
            Ok(())
        }
    }
    #[test]
    fn lifecycle() {
        let mut l = Live::default();
        let mut f = Fake::default();
        l.begin(false).unwrap();
        assert!(l.begin(false).is_err());
        let state = || Sync {
            height: 100,
            peers: 3,
            target: 106,
            verified: true,
            syncing: false,
        };
        advance(
            &mut l,
            &mut f,
            Sync {
                peers: 0,
                ..state()
            },
            50,
        )
        .unwrap();
        assert_eq!(l.phase, Phase::Synchronizing);
        advance(&mut l, &mut f, state(), 50).unwrap();
        assert_eq!(l.phase, Phase::Starting);
        l.output("MFC_CUDA_HASHRATE load=50 hps=234567", true);
        l.output("Successfully mined block on top of: 0x0", false);
        advance(&mut l, &mut f, state(), 50).unwrap();
        assert_eq!(l.phase, Phase::Mining);
        assert_eq!(l.rate, Some(234567));
        assert_eq!(l.blocks, 1);
        advance(
            &mut l,
            &mut f,
            Sync {
                verified: false,
                ..state()
            },
            50,
        )
        .unwrap();
        assert!(l.rate.is_none());
        l.phase = Phase::Stopping;
        advance(&mut l, &mut f, state(), 50).unwrap();
        assert_eq!(f.0, [0, 50, 50, 0, 0]);
        l.finish(None);
        assert!(!l.active());
    }
    #[test]
    fn cpu_gate() {
        let c = Config {
            cpu: true,
            threads: 3,
            ..Default::default()
        };
        assert_eq!(c.node_threads(), 3);
        assert_eq!(Config::default().node_threads(), 0);
        let mut l = Live::default();
        l.begin(true).unwrap();
        let mut f = Fake::default();
        let ready = || Sync {
            height: 10,
            target: 10,
            peers: 1,
            verified: true,
            syncing: false,
        };
        advance(&mut l, &mut f, Sync::default(), c.workload()).unwrap();
        advance(&mut l, &mut f, ready(), c.workload()).unwrap();
        l.output("Imported #10", false);
        l.output("MFC_CUDA_HASHRATE load=3 hps=888", true);
        l.output("MFC_HASHRATE threads=2 hps=12", false);
        advance(&mut l, &mut f, ready(), c.workload()).unwrap();
        assert_eq!(l.rate, None);
        l.output("MFC_HASHRATE threads=3 hps=34", false);
        advance(&mut l, &mut f, ready(), c.workload()).unwrap();
        assert_eq!((l.phase, l.rate, l.blocks), (Phase::Mining, Some(34), 0));
        l.sample.as_mut().unwrap().2 -= Duration::from_secs(13);
        advance(&mut l, &mut f, ready(), c.workload()).unwrap();
        assert_eq!(l.rate, None);
        assert_eq!(f.0, [0, 3, 3, 3, 3]);
    }
    #[test]
    fn node_argv_and_payout() {
        for cpu in [true, false] {
            let c = Config {
                cpu,
                threads: 3,
                address: "mfcx1qr0q6mcy33zau35pvz8qnt87z02mzmrp04ehd7n0d4m67rg8c4axwm22jed".into(),
                ..Default::default()
            };
            let cmd = node_command(
                Path::new("bin"),
                Path::new("data"),
                "1234",
                Path::new("gate"),
                &c,
            )
            .unwrap();
            let args: Vec<_> = cmd.get_args().map(|a| a.to_str().unwrap()).collect();
            let get = |flag: &str| args[args.iter().position(|a| *a == flag).unwrap() + 1];
            assert_eq!(get("--pow-mining-threads"), if cpu { "3" } else { "0" });
            assert_eq!(get("--rpc-methods"), "safe");
            assert!(!args.iter().any(|a| a.contains("external")));
            assert_eq!(
                get("--pow-payout-account"),
                network::account(&c.address).unwrap()
            );
            assert_eq!(
                args.iter()
                    .filter(|a| **a == "--pow-payout-account")
                    .count(),
                1
            );
        }
    }
    #[test]
    fn duty_cycle_file() {
        let mut gate =
            Gate(std::env::temp_dir().join(format!("mymfc-test-{}-gate", std::process::id())));
        for load in [25, 50, 75, 100] {
            gate.set(load).unwrap();
            assert_eq!(
                fs::read_to_string(&gate.0).unwrap().trim(),
                load.to_string()
            );
        }
        gate.set(0).unwrap();
        assert!(!gate.0.exists());
    }
    #[test]
    fn parsing() {
        assert_eq!(
            parse_rate("MFC_CUDA_HASHRATE hps=77", false),
            Some((100, 77))
        );
        assert_eq!(parse_rate("MFC_CUDA_HASHRATE hps=-2", false), None)
    }
}
