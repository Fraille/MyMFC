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
#[derive(Clone, Serialize, Default)]
pub struct Reading {
    pub id: String,
    pub pid: Option<u32>,
    pub rate: Option<u64>,
    pub load: u32,
    pub reason: Option<&'static str>,
    #[serde(skip)]
    sample: Option<(u32, u64, Instant)>,
}
impl Reading {
    fn reset(&mut self) {
        self.rate = None;
        self.sample = None;
        self.load = 0;
        self.reason = None;
    }
    fn refresh(&mut self) {
        self.rate = self
            .sample
            .filter(|(v, _, at)| *v == self.load && at.elapsed().as_secs() < 12)
            .map(|(_, h, _)| h);
    }
}
#[derive(Serialize, Default)]
pub struct Live {
    pub phase: Phase,
    pub workers: Vec<Reading>,
    #[serde(skip)]
    generation: u64,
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
}
impl Live {
    pub fn active(&self) -> bool {
        !matches!(self.phase, Phase::Idle | Phase::Error)
    }
    pub fn begin(&mut self, c: &Config) -> Result<()> {
        ensure!(!self.active(), "A session is already running");
        *self = Self {
            phase: Phase::Preparing,
            generation: self.generation.wrapping_add(1),
            workers: c
                .uses_cpu()
                .then_some("cpu")
                .into_iter()
                .chain(c.gpu_ids())
                .map(|id| Reading {
                    id: id.into(),
                    ..Default::default()
                })
                .collect(),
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
    fn output(&mut self, line: &str, id: &str) -> Option<u64> {
        let gpu = id != "cpu";
        #[cfg(target_os = "macos")]
        let sample = if id == platform::METAL_ID {
            platform::metal_rate(line)
        } else {
            parse_rate(line, !gpu)
        };
        #[cfg(not(target_os = "macos"))]
        let sample = parse_rate(line, !gpu);
        if let Some((load, rate)) = sample
            && let Some(worker) = self.workers.iter_mut().find(|w| w.id == id)
        {
            worker.sample = Some((load, rate, Instant::now()));
        }
        let height = if gpu { None } else { mined_height(line) };
        if height.is_some() {
            self.blocks = self.blocks.saturating_add(1);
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
            return None;
        }
        self.log(format!(
            "{}  {}",
            if gpu {
                if cfg!(target_os = "macos") {
                    "Metal".to_owned()
                } else {
                    format!("CUDA …{}", &id[id.len().saturating_sub(6)..])
                }
            } else {
                "Node".into()
            },
            line.chars()
                .filter(|c| !c.is_control())
                .take(400)
                .collect::<String>()
        ));
        height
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
        self.workers.clear();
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
fn pause_all(gates: &mut [impl Control]) -> Result<()> {
    let mut result = Ok(());
    for gate in gates {
        if let Err(e) = gate.set(0) {
            result = Err(e)
        }
    }
    result
}
fn tick(l: &mut Live, gates: &mut [impl Control], s: Sync) -> Result<()> {
    ensure!(
        !l.workers.is_empty() && gates.len() == l.workers.len(),
        "Worker configuration mismatch"
    );
    if l.phase == Phase::Stopping {
        return pause_all(gates);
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
        pause_all(gates)?;
        l.phase = Phase::Synchronizing;
        l.rate = None;
        for w in &mut l.workers {
            w.reset()
        }
    } else {
        for (gate, w) in gates.iter_mut().zip(&mut l.workers) {
            if !matches!(l.phase, Phase::Starting | Phase::Mining) {
                w.sample = None
            }
            gate.set(w.load)?;
            w.refresh();
        }
        let waiting = l.workers.iter().find(|w| w.rate.is_none_or(|v| v == 0));
        l.rate = if waiting.is_some() && l.workers.len() > 1 {
            None
        } else {
            l.workers
                .iter()
                .try_fold(0u64, |sum, w| sum.checked_add(w.rate?))
        };
        if let Some(w) = waiting {
            l.phase = Phase::Starting;
            let name = if w.id == "cpu" {
                "CPU".to_string()
            } else {
                format!("GPU …{}", &w.id[w.id.len().saturating_sub(6)..])
            };
            l.diagnosis = Some(if w.rate == Some(0) {
                format!("{name} reported zero hashrate")
            } else {
                format!("Waiting for a fresh hashrate sample from {name}")
            });
        } else {
            ensure!(l.rate.is_some(), "Combined hashrate out of range");
            l.phase = Phase::Mining;
        }
    }
    Ok(())
}

// The pinned node reports each locally imported block independently of RUST_LOG.
// An import is an observation, not evidence of finality or a reward.
fn mined_height(line: &str) -> Option<u64> {
    let (number, hash) = line
        .strip_prefix("MFC_BLOCK_FOUND height=")?
        .split_once(" hash=0x")?;
    let height = number.parse::<u32>().ok()?;
    (height > 0
        && number == height.to_string()
        && hash.len() == 64
        && hash.bytes().all(|b| b.is_ascii_hexdigit()))
    .then_some(u64::from(height))
}

#[derive(Clone)]
struct LogSource {
    id: i64,
    device: String,
    generation: u64,
    endpoint: Option<String>,
}
fn drain(stream: impl Read + Send + 'static, rig: Arc<Rig>, source: LogSource, pid: u32) {
    thread::spawn(move || {
        for bytes in BufReader::new(stream).split(b'\n').map_while(Result::ok) {
            let mut l = rig.live.lock().unwrap();
            let active_pid = if source.endpoint.is_some() {
                l.node
            } else {
                l.workers
                    .iter()
                    .find(|w| w.id == source.device)
                    .and_then(|w| w.pid)
            };
            if l.generation != source.generation || active_pid != Some(pid) || !l.active() {
                break;
            }
            let raw = String::from_utf8_lossy(&bytes);
            if let Some(found) = l.output(raw.trim(), &source.device)
                && source.endpoint.is_some()
            {
                let at = now();
                let rate = l.rate;
                drop(l);
                let height = Some(found);
                rig.alerts.emit(crate::notifications::Event::Block(height));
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
    if source.endpoint.is_some() {
        l.node = Some(child.id());
    } else if !cfg!(target_os = "macos") {
        l.cuda.get_or_insert(child.id());
    }
    if let Some(w) = l.workers.iter_mut().find(|w| w.id == source.device) {
        w.pid = Some(child.id());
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

pub(crate) fn selected(cards: &[Gpu], age: Duration, c: &Config) -> Result<Vec<Gpu>> {
    if c.cpu {
        return Ok(Vec::new());
    }
    ensure!(age < Duration::from_secs(8), "GPU monitor unresponsive");
    c.gpu_ids()
        .map(|id| {
            let g = cards
                .iter()
                .find(|g| g.uuid == id)
                .context("Selected GPU unavailable")?;
            ensure!(
                g.temp.context("GPU temperature unavailable")? < c.limit,
                "GPU {} reached the configured temperature limit",
                g.index
            );
            #[cfg(target_os = "macos")]
            if g.uuid == platform::METAL_ID {
                ensure!(g.compute == "Metal", "Apple Metal GPU unavailable");
                return Ok(g.clone());
            }
            ensure!(
                g.compute.parse::<f32>()? >= 7.5,
                "GPU {} requires CUDA compute capability 7.5 or higher",
                g.index
            );
            Ok(g.clone())
        })
        .collect()
}
fn sensor(rig: &Rig, c: &Config) -> Result<Vec<Gpu>> {
    let hw = rig.hardware.lock().unwrap();
    selected(&hw.1, hw.0.elapsed(), c)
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
fn check_workers<W: Worker>(node: &mut W, gpus: &mut [W]) -> Result<()> {
    if !node.alive()? {
        return Err(Fault::NodeExit.into());
    }
    for gpu in gpus {
        if !gpu.alive()? {
            return Err(Fault::GpuExit.into());
        }
    }
    Ok(())
}
fn stop_workers<W: Worker>(node: &mut W, gpus: &mut [W], emergency: bool) {
    for gpu in gpus {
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
    let mut cmd = Command::new(dir.join(platform::NODE));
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
fn run(
    rig: &Arc<Rig>,
    config: &Config,
    id: i64,
    link: &mut crate::notifications::Link,
) -> Result<()> {
    let dir = rig.components();
    let _locks = platform::verify(&dir)?;
    let job = Arc::new(Job::new()?);
    *rig.job.lock().unwrap() = Arc::downgrade(&job);
    let data = rig.root.join("node-data");
    let spec = dir.join("chain-spec.raw.json");
    let exe = dir.join(platform::NODE);
    let runtime = rig.root.join("runtime");
    fs::create_dir_all(&runtime)?;
    let generation = {
        let mut l = rig.live.lock().unwrap();
        l.generation = l.generation.wrapping_add(1);
        l.generation
    };
    let cpu_path = runtime.join(format!("cpu-{id}-{generation}"));
    let mut gates: Vec<Gate> = config
        .uses_cpu()
        .then(|| Gate(cpu_path.clone()))
        .into_iter()
        .chain(config.gpu_ids().enumerate().map(|(n, _)| {
            let backend = if cfg!(target_os = "macos") {
                "metal"
            } else {
                "cuda"
            };
            Gate(runtime.join(format!("{backend}-{id}-{generation}-{n}")))
        }))
        .collect();
    pause_all(&mut gates)?;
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
        &mut node_command(&dir, &data, &port, &cpu_path, config)?,
        rig,
        LogSource {
            id,
            device: "cpu".into(),
            generation,
            endpoint: Some(endpoint.url.clone()),
        },
    )?;
    let mut gpu_workers = Vec::<Child>::new();
    let mut remote = None;
    let mut last_check = Instant::now() - Duration::from_secs(60);
    let mut last_good = Instant::now();
    let mut meter = platform::Meter::new();
    let mut sampled = None::<Instant>;
    let mut was_mining = false;
    let mut watchdog = Watchdog::default();
    let mut controllers: Vec<_> = config
        .gpu_ids()
        .map(|_| crate::smart::Controller::default())
        .collect();
    let mut timers: Vec<_> = gates.iter().map(|_| Watchdog::default()).collect();
    let result = (|| -> Result<()> {
        while !rig.cancelled() {
            #[cfg(target_os = "macos")]
            if !rig.cancelled() {
                job.check_guard()?;
            }
            check_workers(&mut node, &mut gpu_workers)?;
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
            if !rig.cancelled() && link.update(state.peers > 0, Instant::now()) {
                rig.alerts.emit(crate::notifications::Event::Disconnected);
            }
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
                        && gpu_workers.is_empty()
                        && !rig.cancelled()
                    {
                        for (i, uuid) in config.gpu_ids().enumerate() {
                            if rig.cancelled() {
                                break;
                            }
                            // RPC and public head checks can outlive a sensor sample.
                            sensor(rig, config)?;
                            let gate = &gates[i + usize::from(config.uses_cpu())];
                            #[cfg(target_os = "macos")]
                            let mut cmd = platform::metal_command(&dir, &port, &gate.0)?;
                            #[cfg(not(target_os = "macos"))]
                            let mut cmd = {
                                let mut cmd = Command::new(dir.join(platform::CUDA));
                                cmd.current_dir(&runtime)
                                    .env("CUDA_VISIBLE_DEVICES", uuid)
                                    .args(["--device", "0", "--rpc", &endpoint.url, "--gate"])
                                    .arg(gate.0.file_name().unwrap());
                                cmd
                            };
                            gpu_workers.push(launch(
                                &job,
                                &mut cmd,
                                rig,
                                LogSource {
                                    id,
                                    device: uuid.into(),
                                    generation,
                                    endpoint: None,
                                },
                            )?);
                        }
                    }
                }
            }
            if rig.cancelled() {
                break;
            }
            let (base, policy, caps) = {
                let c = rig.config.lock().unwrap();
                (c.workload(), c.smart.clone(), c.devices.caps.clone())
            };
            let idle = (!config.cpu && policy.enabled)
                .then(platform::idle_seconds)
                .flatten();
            // Recheck after RPC and desktop waits, before opening any gates.
            check_workers(&mut node, &mut gpu_workers)?;
            let cards = sensor(rig, config)?;
            watchdog.progress(
                Instant::now(),
                state.height,
                state.peers > 0 && state.height.saturating_add(6) < state.target,
            )?;
            let due = sampled.is_none_or(|at| at.elapsed().as_secs() >= 5);
            let sample = {
                let mut l = rig.live.lock().unwrap();
                if config.uses_cpu() {
                    l.workers[0].load = config.threads;
                }
                for ((card, control), w) in cards
                    .iter()
                    .zip(&mut controllers)
                    .zip(l.workers.iter_mut().skip(usize::from(config.uses_cpu())))
                {
                    let ceiling = base.min(*caps.get(&card.uuid).unwrap_or(&100));
                    let d = control.decide(
                        &policy,
                        ceiling,
                        config.limit,
                        card.temp.context("GPU temperature unavailable")?,
                        idle,
                        Instant::now(),
                    );
                    w.load = d.load;
                    w.reason = policy.enabled.then_some(d.reason);
                }
                tick(&mut l, &mut gates, state)?;
                let enabled = matches!(l.phase, Phase::Starting | Phase::Mining);
                for (w, timer) in l.workers.iter().zip(&mut timers) {
                    timer.rate(Instant::now(), enabled, w.rate)?
                }
                due.then(|| (l.rate, l.blocks, l.workers.clone()))
            };
            if let Some((rate, blocks, workers)) = sample {
                #[cfg(unix)]
                let (cards, energy) = {
                    let mut cards = cards;
                    let energy = meter.sample(&mut cards);
                    (cards, energy)
                };
                #[cfg(windows)]
                let energy = meter.sample();
                let energy = energy.filter(|_| was_mining);
                was_mining = rate.is_some_and(|v| v > 0);
                rig.store.lock().unwrap().sample_devices(
                    id,
                    rate,
                    &cards,
                    blocks,
                    &workers,
                    energy.filter(|_| was_mining),
                )?;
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
    let gate_result = pause_all(&mut gates);
    stop_workers(
        &mut node,
        &mut gpu_workers,
        rig.emergency.load(Ordering::Acquire) || gate_result.is_err(),
    );
    gate_result.context("Could not disable the mining gate")?;
    result
}

pub fn supervise(rig: &Arc<Rig>, config: Config) -> Result<()> {
    let cards = sensor(rig, &config)?;
    let id = rig.store.lock().unwrap().start(&config, &cards)?;
    let cancelled = || {
        rig.cancelled()
            || rig.exiting.load(Ordering::Acquire)
            || rig.thermal.load(Ordering::Acquire)
            || rig.emergency.load(Ordering::Acquire)
    };
    let mut link = crate::notifications::Link::default();
    let result = recovery::recover(
        cancelled,
        || {
            sensor(rig, &config)?;
            let result = run(rig, &config, id, &mut link);
            if !cancelled()
                && matches!(
                    result
                        .as_ref()
                        .err()
                        .and_then(|e| e.downcast_ref::<Fault>()),
                    Some(Fault::NodeExit | Fault::Rpc)
                )
                && link.lost()
            {
                rig.alerts.emit(crate::notifications::Event::Disconnected);
            }
            result
        },
        |fault, attempt, delay| {
            let blocks = {
                let mut l = rig.live.lock().unwrap();
                if cancelled() {
                    return Ok(());
                }
                l.phase = Phase::Recovering;
                for w in &mut l.workers {
                    w.reset();
                    w.pid = None;
                }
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
        l.begin(&Config::default()).unwrap();
        let mut gate = Fake::default();
        let state = |peers, verified| Sync {
            height: 101,
            target: 102,
            peers,
            verified,
            syncing: false,
        };
        advance(&mut l, &mut gate, state(2, true), 50).unwrap();
        l.output("MFC_CUDA_HASHRATE load=50 hps=0", "");
        advance(&mut l, &mut gate, state(2, true), 50).unwrap();
        assert_eq!(l.phase, Phase::Starting);
        assert!(l.diagnosis.as_ref().unwrap().contains("zero"));
        advance(&mut l, &mut gate, state(0, true), 50).unwrap();
        l.output("MFC_CUDA_HASHRATE load=50 hps=100", "");
        advance(&mut l, &mut gate, state(2, false), 50).unwrap();
        advance(&mut l, &mut gate, state(2, true), 50).unwrap();
        assert_eq!(l.rate, None);
        l.output("MFC_CUDA_HASHRATE load=50 hps=200", "");
        advance(&mut l, &mut gate, state(2, true), 50).unwrap();
        assert_eq!(l.rate, Some(200));
        assert!(l.diagnosis.is_none());
        assert_eq!(gate.0, [50, 50, 0, 0, 50, 50]);
    }
    #[derive(Default)]
    struct Fake(Vec<u32>);
    fn advance(l: &mut Live, gate: &mut Fake, s: Sync, load: u32) -> Result<()> {
        l.workers[0].load = load;
        tick(l, std::slice::from_mut(gate), s)
    }
    #[test]
    #[cfg(target_os = "macos")]
    fn metal_requires_sync_fresh_temperature_and_matching_load() {
        let c = Config {
            gpu: platform::METAL_ID.into(),
            ..Config::default()
        };
        c.validate().unwrap();
        assert_eq!(c.node_threads(), 0);
        let mut card = Gpu {
            uuid: c.gpu.clone(),
            compute: "Metal".into(),
            ..Default::default()
        };
        let valid = |card: &Gpu, age| {
            selected(std::slice::from_ref(card), Duration::from_secs(age), &c).is_ok()
        };
        assert!(!valid(&card, 0));
        card.temp = Some(c.limit);
        assert!(!valid(&card, 0));
        card.temp = Some(55);
        assert!(!valid(&card, 8));
        assert!(valid(&card, 1));
        let mut l = Live::default();
        l.begin(&c).unwrap();
        let mut gate = Fake::default();
        let ready = |verified| Sync {
            height: 100,
            peers: 2,
            target: 100,
            verified,
            syncing: false,
        };
        advance(&mut l, &mut gate, ready(false), 25).unwrap();
        advance(&mut l, &mut gate, ready(true), 25).unwrap();
        l.output("MFC_CUDA_HASHRATE load=25 hps=123", platform::METAL_ID);
        assert!(l.workers[0].sample.is_none());
        l.output("MFC_METAL_HASHRATE load=50 hps=123", platform::METAL_ID);
        advance(&mut l, &mut gate, ready(true), 25).unwrap();
        assert!(l.rate.is_none());
        l.output("MFC_METAL_HASHRATE load=25 hps=789", platform::METAL_ID);
        advance(&mut l, &mut gate, ready(true), 25).unwrap();
        assert_eq!(l.rate, Some(789));
        advance(&mut l, &mut gate, ready(false), 25).unwrap();
        assert_eq!(gate.0, [0, 25, 25, 25, 0]);
        assert!(l.rate.is_none());
    }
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
    fn hybrid_failure_stops_the_entire_group() {
        for failed in 0..3 {
            let child = |index| FakeChild {
                running: index != failed,
                forced: false,
            };
            let mut node = child(0);
            let mut cuda = [child(1), child(2)];
            let fault = check_workers(&mut node, &mut cuda).unwrap_err();
            let expected = if failed == 0 {
                Fault::NodeExit
            } else {
                Fault::GpuExit
            };
            assert_eq!(fault.downcast_ref::<Fault>(), Some(&expected));
            stop_workers(&mut node, &mut cuda, false);
            assert!(!node.running && !node.forced);
            assert!(cuda.iter().all(|w| !w.running && w.forced));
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
        check_workers(&mut node, std::slice::from_mut(&mut cuda)).unwrap();
        stop_workers(&mut node, std::slice::from_mut(&mut cuda), false);
        assert!(!node.running && !node.forced && cuda.forced && !cuda.running);
        node = fake();
        assert!(check_workers(&mut node, std::slice::from_mut(&mut cuda)).is_err());
        stop_workers(&mut node, &mut [], true);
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
        l.begin(&Config::default()).unwrap();
        assert!(l.begin(&Config::default()).is_err());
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
        l.output("MFC_CUDA_HASHRATE load=50 hps=234567", "");
        let marker = format!("MFC_BLOCK_FOUND height=632700 hash=0x{}", "ab".repeat(32));
        assert_eq!(
            l.output("Successfully mined block on top of: 0x0", "cpu"),
            None
        );
        assert_eq!(
            l.output("MFC_BLOCK_FOUND height=632700 hash=0xab", "cpu"),
            None
        );
        assert_eq!(l.output(&marker, "gpu"), None);
        assert_eq!(l.output(&marker, "cpu"), Some(632700));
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
        l.begin(&c).unwrap();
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
        l.output("Imported #10", "cpu");
        l.output("MFC_CUDA_HASHRATE load=3 hps=888", "");
        l.output("MFC_HASHRATE threads=2 hps=12", "cpu");
        advance(&mut l, &mut f, ready(), c.workload()).unwrap();
        assert_eq!(l.rate, None);
        l.output("MFC_HASHRATE threads=3 hps=34", "cpu");
        advance(&mut l, &mut f, ready(), c.workload()).unwrap();
        assert_eq!((l.phase, l.rate, l.blocks), (Phase::Mining, Some(34), 0));
        l.workers[0].sample.as_mut().unwrap().2 -= Duration::from_secs(13);
        advance(&mut l, &mut f, ready(), c.workload()).unwrap();
        assert_eq!(l.rate, None);
        assert_eq!(f.0, [0, 3, 3, 3, 3]);
    }
    #[test]
    fn node_argv_and_payout() {
        for (cpu, hybrid) in [(true, false), (false, false), (false, true)] {
            let c = Config {
                cpu,
                devices: crate::Selection {
                    hybrid,
                    ..Default::default()
                },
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
            assert_eq!(
                get("--pow-mining-threads"),
                if cpu || hybrid { "3" } else { "0" }
            );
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

#[cfg(test)]
#[path = "worker_tests.rs"]
mod worker_tests;
