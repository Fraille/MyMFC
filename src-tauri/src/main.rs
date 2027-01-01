#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod analytics;
mod contacts;
mod mining;
mod network;
mod notifications;
mod platform;
mod recovery;
mod release;
mod schedule;
mod smart;
mod storage;
mod transfer;
#[cfg_attr(windows, path = "platform/windows/updates.rs")]
#[cfg_attr(unix, path = "platform/unix/updates.rs")]
mod updates;
mod vault;
mod wallet;
mod wallet_screen;
use anyhow::{Result, ensure};
use mining::{Live, Phase};
use platform::{Gpu, Job};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs::File,
    path::PathBuf,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use storage::Store;
use tauri::{Manager, State};
use tauri::{menu::MenuBuilder, tray::TrayIconBuilder};

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
struct Config {
    #[serde(default)]
    devices: Selection,
    #[serde(default)]
    cpu: bool,
    #[serde(default)]
    smart: smart::Policy,
    #[serde(default)]
    schedule: schedule::Schedule,
    #[serde(default)]
    week: schedule::Week,
    #[serde(default = "one_thread")]
    threads: u32,
    address: String,
    gpu: String,
    load: u32,
    limit: u32,
    refresh: u32,
    tray: bool,
}
fn one_thread() -> u32 {
    1
}
fn capacity() -> u32 {
    thread::available_parallelism().map_or(1, |n| n.get() as u32)
}
impl Default for Config {
    fn default() -> Self {
        Self {
            devices: Default::default(),
            cpu: false,
            smart: Default::default(),
            schedule: Default::default(),
            week: Default::default(),
            threads: one_thread(),
            address: String::new(),
            gpu: String::new(),
            load: 50,
            limit: 82,
            refresh: 30,
            tray: false,
        }
    }
}
#[derive(Default, Serialize, Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
struct Selection {
    hybrid: bool,
    extra: Vec<String>,
    caps: std::collections::BTreeMap<String, u32>,
}
fn gpu_id(s: &str) -> bool {
    #[cfg(target_os = "macos")]
    if s == platform::METAL_ID {
        return true;
    }
    s.len() == 40
        && s.starts_with("GPU-")
        && s.bytes().enumerate().skip(4).all(|(i, b)| {
            if matches!(i, 12 | 17 | 22 | 27) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}
impl Config {
    fn gpu_ids(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.gpu.as_str())
            .chain(self.devices.extra.iter().map(String::as_str))
            .filter(|_| !self.cpu)
    }
    fn uses_cpu(&self) -> bool {
        self.cpu || self.devices.hybrid
    }

    fn node_threads(&self) -> u32 {
        if self.uses_cpu() { self.threads } else { 0 }
    }
    fn workload(&self) -> u32 {
        self.base_load().0
    }
    fn base_load(&self) -> (u32, bool) {
        if self.cpu {
            (self.threads, false)
        } else {
            self.schedule.current(&self.week, self.load)
        }
    }
    fn validate(&self) -> Result<()> {
        ensure!(
            self.threads > 0 && self.threads <= 65535,
            "Invalid CPU thread count"
        );
        self.schedule.validate()?;
        self.week.validate()?;
        self.smart.validate()?;
        if !self.address.is_empty() {
            network::account(&self.address)?;
        }
        ensure!(!(self.cpu && self.devices.hybrid), "Choose one device mode");
        ensure!(
            self.gpu.is_empty() || gpu_id(&self.gpu),
            "Invalid GPU identifier"
        );
        ensure!(
            !self.gpu.is_empty() || self.devices.extra.is_empty(),
            "Select a primary GPU"
        );
        let mut ids = std::collections::HashSet::from([self.gpu.to_ascii_lowercase()]);
        for id in &self.devices.extra {
            ensure!(
                gpu_id(id) && ids.insert(id.to_ascii_lowercase()),
                "Invalid or duplicate GPU"
            );
        }
        ensure!(
            self.devices
                .caps
                .iter()
                .all(|(id, n)| gpu_id(id) && matches!(n, 25 | 50 | 75 | 100)),
            "Invalid GPU load cap"
        );
        ensure!(
            matches!(self.load, 25 | 50 | 75 | 100)
                && (65..=85).contains(&self.limit)
                && matches!(self.refresh, 30 | 60 | 120),
            "Invalid load, temperature or refresh setting"
        );
        Ok(())
    }
}
struct Rig {
    #[cfg(target_os = "linux")]
    tray: Mutex<platform::tray::Status>,
    #[cfg(target_os = "macos")]
    menu_ready: AtomicBool,
    alerts: notifications::Alerts,
    exiting: AtomicBool,
    console_request: AtomicU32,
    wallet_epoch: AtomicU32,
    _lock: File,
    root: PathBuf,
    store: Mutex<Store>,
    config: Mutex<Config>,
    live: Mutex<Live>,
    hardware: Mutex<(Instant, Vec<Gpu>, Option<String>)>,
    http: reqwest::blocking::Client,
    stop: AtomicBool,
    emergency: AtomicBool,
    job: Mutex<Weak<Job>>,
    thermal: AtomicBool,
    restart: AtomicBool,
}
impl Rig {
    fn new(root: PathBuf, lock: File, store: Store) -> Result<Self> {
        let c = store.config()?;
        #[cfg(target_os = "macos")]
        let c = if platform::validate_device(&c).is_ok() {
            c
        } else {
            // New and pre-Metal profiles default to CPU, never to an implicit GPU.
            Config {
                cpu: true,
                gpu: String::new(),
                devices: Selection::default(),
                smart: Default::default(),
                ..c
            }
        };
        Ok(Self {
            #[cfg(target_os = "linux")]
            tray: Mutex::default(),
            #[cfg(target_os = "macos")]
            menu_ready: AtomicBool::new(false),
            alerts: notifications::Alerts::new(&store),
            exiting: AtomicBool::new(false),
            console_request: AtomicU32::new(0),
            wallet_epoch: AtomicU32::new(0),
            _lock: lock,
            root,
            store: Mutex::new(store),
            config: Mutex::new(c),
            hardware: Mutex::new((Instant::now(), vec![], None)),
            live: Mutex::default(),
            http: network::client()?,
            stop: AtomicBool::new(false),
            emergency: AtomicBool::new(false),
            thermal: AtomicBool::new(false),
            restart: AtomicBool::new(false),
            job: Mutex::default(),
        })
    }

    fn tray_available(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            self.tray.lock().unwrap().available(Instant::now())
        }
        #[cfg(target_os = "macos")]
        {
            self.menu_ready.load(Ordering::Acquire)
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        {
            true
        }
    }

    fn use_tray(&self) -> bool {
        !self.exiting.load(Ordering::Acquire)
            && self.config.lock().unwrap().tray
            && self.tray_available()
    }

    fn begin_quit(&self) -> bool {
        if self.exiting.swap(true, Ordering::AcqRel) {
            return false;
        }
        self.halt(false);
        true
    }

    fn finish_quit(&self, polls: usize) {
        for _ in 0..polls {
            if !self.live.lock().unwrap().active() {
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
        self.halt(true);
    }

    fn components(&self) -> PathBuf {
        #[cfg(target_os = "linux")]
        {
            PathBuf::from(platform::COMPONENT_DIR)
        }
        #[cfg(target_os = "macos")]
        {
            platform::components_dir().unwrap_or_default()
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        self.root.join("components/1.10.4")
    }
    fn cancelled(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }
    fn halt(&self, urgent: bool) {
        self.request_stop(urgent, false)
    }
    fn request_stop(&self, urgent: bool, again: bool) {
        let mut l = self.live.lock().unwrap();
        if !l.active() || (again && l.phase == Phase::Stopping) {
            return;
        }
        self.restart.store(again, Ordering::Release);
        {
            l.phase = Phase::Stopping;
            self.stop.store(true, Ordering::Release);
            if urgent {
                self.emergency.store(true, Ordering::Release);
                if let Some(job) = self.job.lock().unwrap().upgrade() {
                    job.terminate();
                }
            }
        }
    }
    fn monitor(&self) {
        let sample = platform::devices();
        let mut hw = self.hardware.lock().unwrap();
        *hw = match sample {
            Ok(v) => (Instant::now(), v, None),
            Err(e) => (Instant::now(), vec![], Some(e.to_string())),
        };
        let c = self.config.lock().unwrap().clone();
        let unsafe_temp = c.gpu_ids().any(|id| {
            hw.1.iter()
                .find(|g| g.uuid == id)
                .and_then(|g| g.temp)
                .is_none_or(|t| t >= c.limit)
        });
        drop(hw);
        if !c.cpu && unsafe_temp && self.live.lock().unwrap().active() {
            self.thermal.store(true, Ordering::Release);
            self.halt(true);
        }
    }
}
type App<'a> = State<'a, Arc<Rig>>;
#[tauri::command]
fn snapshot(rig: App) -> Value {
    let hw = rig.hardware.lock().unwrap();
    let config = rig.config.lock().unwrap();
    let (workload, scheduled) = config.base_load();
    let devices =
        if cfg!(target_os = "macos") && (config.cpu || hw.0.elapsed() >= Duration::from_secs(8)) {
            &[][..]
        } else {
            hw.1.as_slice()
        };
    drop(config);
    let l = rig.live.lock().unwrap();
    json!({"networkNotices":&*rig.alerts.network_status.lock().unwrap(),"trayAvailable":rig.tray_available(),"walletEpoch":rig.wallet_epoch.load(Ordering::Relaxed),"consoleRequest":rig.console_request.load(Ordering::Relaxed),"workload":workload,"scheduled":scheduled,"capacity":capacity(),"live":&*l,"devices":devices,"sensorError":hw.2})
}
#[tauri::command]
fn configuration(rig: App) -> Value {
    let config = json!({"settings":&*rig.config.lock().unwrap(),"root":rig.root, "linux":cfg!(target_os="linux"), "macos":cfg!(target_os="macos")});
    #[cfg(unix)]
    {
        updates::restart::startup(config)
    }
    #[cfg(windows)]
    {
        config
    }
}
#[tauri::command]
async fn integrity(rig: App<'_>) -> Result<(), String> {
    let dir = rig.components();
    tauri::async_runtime::spawn_blocking(move || {
        platform::verify(&dir)
            .map(|_| ())
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
fn save(rig: App, config: Config) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    platform::validate_device(&config)?;
    let mut current = rig.config.lock().unwrap();
    if config.uses_cpu() && config.threads > capacity() {
        return Err(format!("Choose between 1 and {} CPU threads.", capacity()));
    }
    let mut allowed = current.clone();
    allowed.load = config.load;
    allowed.devices.caps = config.devices.caps.clone();
    allowed.smart = config.smart.clone();
    allowed.schedule = config.schedule.clone();
    allowed.week = config.week.clone();
    if rig.live.lock().unwrap().active() && allowed != config {
        return Err("Only GPU load, Smart Mining and schedule can change during a session.".into());
    }
    rig.store
        .lock()
        .unwrap()
        .save(&config)
        .map_err(|e| e.to_string())?;
    *current = config;
    Ok(())
}
#[tauri::command]
async fn public_data(rig: App<'_>, topic: String) -> Result<Value, String> {
    let state = rig.inner().clone();
    let a = rig.config.lock().unwrap().address.clone();
    tauri::async_runtime::spawn_blocking(move || {
        network::fetch(&state.http, &topic, &a)
            .and_then(|mut data| {
                if topic == "account" {
                    network::match_rewards(&state, &a, &mut data)?;
                }
                Ok(data)
            })
            .map_err(|_| "Mainnet data unavailable or invalid.".to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn export_analytics(
    app: tauri::AppHandle,
    rig: App<'_>,
    period: String,
    filter: String,
) -> Result<String, String> {
    let path = rig.root.join("history.sqlite");
    let dir = app.path().download_dir().map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || analytics::export(&path, &dir, &period, &filter))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}
#[tauri::command]
async fn local_analytics(rig: App<'_>, topic: String) -> Result<Value, String> {
    let path = rig.root.join("history.sqlite");
    tauri::async_runtime::spawn_blocking(move || {
        platform::database(&path, true)
            .map_err(|e| e.to_string())
            .and_then(|conn| Store(conn).dashboard(&topic).map_err(|e| e.to_string()))
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
fn history(rig: App) -> Result<Value, String> {
    rig.store
        .lock()
        .unwrap()
        .history()
        .map_err(|e| e.to_string())
}
#[tauri::command]
fn clear_logs(rig: App) {
    rig.live.lock().unwrap().logs.clear()
}
#[tauri::command]
fn start(rig: App) -> Result<(), String> {
    if !platform::MINING_AVAILABLE {
        return Err("Mining is unavailable on this platform.".into());
    }
    let rig = rig.inner().clone();
    let config = rig.config.lock().unwrap();
    #[cfg(target_os = "macos")]
    platform::validate_device(&config)?;
    config.validate().map_err(|e| e.to_string())?;
    network::account(&config.address).map_err(|e| e.to_string())?;
    if config.uses_cpu() && config.threads > capacity() {
        return Err(format!("Choose between 1 and {} CPU threads.", capacity()));
    }
    if !config.cpu && config.gpu.is_empty() {
        return Err("Choose an NVIDIA GPU.".into());
    }
    let mut l = rig.live.lock().unwrap();
    if rig.exiting.load(Ordering::Acquire) {
        return Err("MyMFC is closing.".into());
    }
    l.begin(&config).map_err(|e| e.to_string())?;
    rig.stop.store(false, Ordering::Release);
    rig.restart.store(false, Ordering::Release);
    rig.emergency.store(false, Ordering::Release);
    rig.thermal.store(false, Ordering::Release);
    drop(l);
    let mut c = config.clone();
    drop(config);
    thread::spawn(move || {
        loop {
            let mut error = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                mining::supervise(&rig, c.clone())
            }))
            .unwrap_or_else(|_| Err(anyhow::anyhow!("Supervisor failed")))
            .err()
            .map(|e| e.to_string());
            if rig.thermal.load(Ordering::Acquire) {
                error =
                    Some("Safety stop. Temperature limit reached or GPU sensor unavailable.".into())
            }
            if rig.emergency.load(Ordering::Acquire) || error.is_some() {
                rig.alerts.emit(notifications::Event::Stop);
            }
            let config = rig.config.lock().unwrap();
            let mut live = rig.live.lock().unwrap();
            let restart = rig.restart.swap(false, Ordering::AcqRel)
                && !rig.exiting.load(Ordering::Acquire)
                && !rig.emergency.load(Ordering::Acquire)
                && error.is_none();
            live.finish(error);
            if !restart {
                break;
            }
            c = config.clone();
            rig.stop.store(false, Ordering::Release);
            live.begin(&c).expect("Restart follows successful stop");
        }
    });
    Ok(())
}
#[tauri::command]
fn stop(rig: App, urgent: bool, again: bool) {
    rig.request_stop(urgent, again && !urgent)
}
#[tauri::command]
fn external(rig: App, site: String) -> Result<(), String> {
    let base = "https://mf.life/mainnet-explorer/";
    let url = match site.as_str() {
        "releases" => "https://github.com/Fraille/MyMFC/releases".to_string(),
        "network-alerts" => "https://mf.life/alerts/".to_string(),
        "feedback" => "https://fraille.com/feedback/mymfc".to_string(),
        "fraille" => "https://fraille.com".to_string(),
        "explorer" => {
            let c = rig.config.lock().unwrap();
            if c.address.is_empty() {
                base.to_string()
            } else {
                format!("{base}#/account/{}", c.address)
            }
        }
        _ => return Err("Unknown site".into()),
    };
    open::that(url).map_err(|e| e.to_string())
}

fn quit(app: &tauri::AppHandle) {
    let rig = app.state::<Arc<Rig>>().inner().clone();
    if !rig.begin_quit() {
        return;
    }
    let handle = app.clone();
    thread::spawn(move || {
        rig.finish_quit(200);
        handle.exit(0);
    });
}
fn show(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        if w.show().is_err() {
            return;
        }
        #[cfg(target_os = "linux")]
        {
            app.state::<Arc<Rig>>().tray.lock().unwrap().hidden = false;
        }
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}
#[cfg(unix)]
fn hide_to_tray(app: &tauri::AppHandle) {
    let rig = app.state::<Arc<Rig>>();
    if !rig.tray_available() || rig.exiting.load(Ordering::Acquire) {
        return;
    }
    if let Some(window) = app.get_webview_window("main") {
        rig.wallet_epoch.fetch_add(1, Ordering::Relaxed);
        if window.hide().is_ok() {
            #[cfg(target_os = "linux")]
            {
                rig.tray.lock().unwrap().hidden = true;
            }
        }
    }
}

fn tray_state(l: &Live, cards: &[Gpu]) -> (String, bool, bool) {
    let mut text = format!("MyMFC · {:?}", l.phase);
    if l.phase == Phase::Synchronizing {
        if l.peers.unwrap_or(0) == 0 {
            text.push_str("\nWaiting for peers");
        } else if let (Some(h), Some(t)) = (l.height, l.target)
            && t > 0
        {
            text.push_str(&format!(
                " · {:.1}%",
                (h.min(t) as f64 * 1000. / t as f64).floor() / 10.
            ));
        }
    }
    if l.phase == Phase::Mining {
        if let Some(rate) = l.rate {
            let mut n = rate as f64;
            let mut units = ["H/s", "kH/s", "MH/s", "GH/s", "TH/s", "PH/s", "EH/s"].into_iter();
            let mut unit = units.next().unwrap();
            while n >= 1000. {
                n /= 1000.;
                unit = units.next().unwrap();
            }
            text.push_str(&format!("\n{n:.2} {unit}"));
        }
        let suffix = if l.blocks == 1 { "" } else { "s" };
        text.push_str(&format!(" · {} block{suffix}", l.blocks));
        let selected: Vec<_> = l
            .workers
            .iter()
            .filter(|w| w.id != "cpu")
            .filter_map(|w| cards.iter().find(|g| g.uuid == w.id))
            .collect();
        if !selected.is_empty()
            && selected.len() == l.workers.iter().filter(|w| w.id != "cpu").count()
        {
            let temp = selected.iter().filter_map(|g| g.temp).max();
            let power: Option<f64> = selected.iter().map(|g| g.watts).sum();
            if temp.is_some() || power.is_some() {
                text.push_str("\nGPU");
            }
            if let Some(t) = temp {
                text.push_str(&format!(" · {t} °C"));
            }
            if let Some(p) = power {
                text.push_str(&format!(" · {p:.0} W"));
            }
        }
    }
    (text, !l.active(), l.active() && l.phase != Phase::Stopping)
}
fn tray_snapshot(rig: &Rig) -> (String, bool, bool, bool) {
    // Copy the display state before calling native menu APIs on the event loop.
    let hw = rig.hardware.lock().unwrap();
    let age = hw.0.elapsed();
    let fresh_seconds = if cfg!(windows) { 10 } else { 8 };
    let cards = if age.as_secs() < fresh_seconds {
        hw.1.as_slice()
    } else {
        &[]
    };
    #[cfg(unix)]
    let config = rig.config.lock().unwrap();
    let live = rig.live.lock().unwrap();
    let (text, idle, stop) = tray_state(&live, cards);
    let start = idle && platform::MINING_AVAILABLE;
    #[cfg(unix)]
    let start = start
        && !config.address.is_empty()
        && (!config.uses_cpu() || config.threads <= capacity())
        && mining::selected(cards, age, &config).is_ok();
    (text, start, stop, live.active())
}

fn install_tray(app: &tauri::AppHandle) -> Result<()> {
    let start_item = tauri::menu::MenuItem::with_id(
        app,
        "start",
        "Start mining",
        cfg!(windows) && platform::MINING_AVAILABLE,
        None::<&str>,
    )?;
    let stop_item =
        tauri::menu::MenuItem::with_id(app, "normal", "Stop mining", false, None::<&str>)?;
    let emergency_item =
        tauri::menu::MenuItem::with_id(app, "stop", "Emergency stop", cfg!(windows), None::<&str>)?;
    let menu = MenuBuilder::new(app);
    #[cfg(unix)]
    let status_item = tauri::menu::MenuItem::new(app, "MyMFC", false, None::<&str>)?;
    #[cfg(unix)]
    let menu = menu.item(&status_item).separator();
    let menu = menu.text("show", "Show MyMFC");
    #[cfg(unix)]
    let menu = menu.text("hide", "Hide MyMFC");
    let menu = menu
        .text("logs", "Open mining logs")
        .separator()
        .item(&start_item)
        .item(&stop_item)
        .item(&emergency_item)
        .separator()
        .text("exit", "Stop and quit")
        .build()?;
    #[cfg(target_os = "linux")]
    let builder = TrayIconBuilder::with_id(platform::tray::id());
    #[cfg(target_os = "macos")]
    let builder = TrayIconBuilder::with_id("mymfc-menu").show_menu_on_left_click(true);
    #[cfg(windows)]
    let builder = TrayIconBuilder::new();
    #[cfg(not(target_os = "macos"))]
    let builder = builder
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                tauri::tray::TrayIconEvent::Click {
                    button: tauri::tray::MouseButton::Left,
                    button_state: tauri::tray::MouseButtonState::Up,
                    ..
                }
            ) {
                show(tray.app_handle())
            }
        });
    let tray = builder
        .icon(
            app.default_window_icon()
                .ok_or_else(|| anyhow::anyhow!("Missing tray icon"))?
                .clone(),
        )
        .tooltip("MyMFC")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show(app),
            #[cfg(unix)]
            "hide" => hide_to_tray(app),
            "logs" => {
                app.state::<Arc<Rig>>()
                    .console_request
                    .fetch_add(1, Ordering::Relaxed);
                show(app);
            }
            "start" => {
                if let Err(error) = start(app.state::<Arc<Rig>>()) {
                    let rig = app.state::<Arc<Rig>>();
                    let mut live = rig.live.lock().unwrap();
                    if !live.active() {
                        live.finish(Some(error))
                    }
                    drop(live);
                    show(app);
                }
            }
            "normal" => app.state::<Arc<Rig>>().halt(false),
            "stop" => app.state::<Arc<Rig>>().halt(true),
            "exit" => quit(app),
            _ => {}
        })
        .build(app)?;
    let state = app.state::<Arc<Rig>>().inner().clone();
    thread::spawn(move || {
        #[cfg(target_os = "linux")]
        let _tray = tray;
        let mut previous = None;
        while !state.exiting.load(Ordering::Acquire) {
            let current = tray_snapshot(&state);
            if previous.as_ref() != Some(&current) {
                #[cfg(unix)]
                let _ = status_item.set_text(current.0.replace('\n', " · "));
                #[cfg(not(target_os = "linux"))]
                let _ = tray.set_tooltip(Some(&current.0));
                let _ = start_item.set_enabled(current.1);
                #[cfg(unix)]
                let _ = emergency_item.set_enabled(current.3);
                let _ = stop_item.set_enabled(current.2);
                previous = Some(current);
            }
            thread::sleep(Duration::from_secs(1));
        }
    });
    Ok(())
}

fn main() {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--wallet-worker-v1")) {
        vault::worker::serve();
    }
    #[cfg(unix)]
    {
        platform::restrict_new_files();
        if updates::restart::supervisor_requested() {
            std::process::exit(if updates::restart::run().is_ok() {
                0
            } else {
                1
            });
        }
    }
    #[cfg(target_os = "macos")]
    if !platform::migration::before_start() {
        return;
    }
    let context = tauri::generate_context!();
    #[cfg(all(target_os = "macos", debug_assertions))]
    let context = {
        // Debug launches must not create an empty destination before migration.
        let mut debug = context;
        debug.config_mut().identifier.push_str(".development");
        debug
    };
    let builder = tauri::Builder::default();
    #[cfg(windows)]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    builder
        .setup(|app| {
            let root = app.path().app_local_data_dir()?;
            platform::prepare_profile(&root)?;
            let lock = File::options()
                .create(true)
                .truncate(false)
                .write(true)
                .open(root.join("instance.lock"))?;
            lock.try_lock().map_err(|_| "MyMFC is already running")?;
            // A debug WebView loads a development server. Keep it away from live data.
            #[cfg(debug_assertions)]
            let root = root.join("development");
            #[cfg(debug_assertions)]
            platform::prepare_profile(&root)?;
            #[cfg(unix)]
            platform::prepare_databases(&root)?;
            let store = Store::open(&root.join("history.sqlite"))?;
            let rig = Arc::new(Rig::new(root, lock, store)?);
            app.manage(rig.clone());
            #[cfg(target_os = "macos")]
            {
                let ready = platform::desktop::install(app.handle()).is_ok();
                rig.menu_ready.store(ready, Ordering::Release);
            }
            notifications::start(rig.clone());
            thread::spawn(move || {
                while !rig.exiting.load(Ordering::Acquire) {
                    if cfg!(target_os = "macos") {
                        if !rig.config.lock().unwrap().cpu {
                            rig.monitor();
                        }
                    } else if !cfg!(target_os = "linux")
                        || rig.components().is_dir()
                        || rig.live.lock().unwrap().active()
                    {
                        rig.monitor();
                    }
                    thread::sleep(Duration::from_secs(2))
                }
            });
            #[cfg(target_os = "linux")]
            platform::tray::start(app.handle());
            #[cfg(not(any(target_os = "linux", target_os = "macos")))]
            install_tray(app.handle())?;
            Ok(())
        })
        .on_window_event(|w, event| {
            #[cfg(windows)]
            if matches!(event, tauri::WindowEvent::Resized(_)) && w.is_minimized().unwrap_or(false)
            {
                let rig = w.state::<Arc<Rig>>();
                rig.wallet_epoch.fetch_add(1, Ordering::Relaxed);
                if rig.use_tray() {
                    let _ = w.hide();
                }
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let rig = w.state::<Arc<Rig>>();
                api.prevent_close();
                if rig.use_tray() {
                    #[cfg(unix)]
                    hide_to_tray(w.app_handle());
                    #[cfg(windows)]
                    {
                        rig.wallet_epoch.fetch_add(1, Ordering::Relaxed);
                        let _ = w.hide();
                    }
                } else {
                    quit(w.app_handle());
                }
            }
        })
        .invoke_handler(|invoke| {
            #[cfg(target_os = "macos")]
            if !platform::macos_command(invoke.message.command()) {
                invoke.resolver.reject("Unavailable in the macOS preview.");
                return true;
            }
            #[cfg(target_os = "linux")]
            if !platform::linux_command(invoke.message.command()) {
                invoke.resolver.reject("Unavailable in the Linux preview.");
                return true;
            }
            let handle: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool = tauri::generate_handler![
                #[cfg(unix)]
                platform::save_tray,
                notifications::preferences,
                notifications::save_notifications,
                notifications::notification_privacy,
                notifications::test_notification,
                snapshot,
                wallet_screen::protect_wallet_screen,
                configuration,
                integrity,
                updates::check_updates,
                updates::download_update,
                updates::install_update,
                #[cfg(unix)]
                updates::update_ready,
                save,
                transfer::review_transfer,
                transfer::cancel_transfer,
                transfer::confirm_transfer,
                transfer::transfer_status,
                vault::local_accounts,
                vault::new_phrase,
                vault::preview_phrase,
                vault::save_local_account,
                vault::check_local_account,
                vault::change_local_password,
                vault::backup::export_backup,
                vault::backup::choose_backup,
                vault::backup::inspect_backup,
                vault::backup::restore_backup,
                vault::backup::forget_backup,
                contacts::wallet_contacts,
                wallet::watch_accounts,
                wallet::receive_qr,
                wallet::wallet_activity,
                local_analytics,
                export_analytics,
                public_data,
                history,
                clear_logs,
                start,
                stop,
                external
            ];
            handle(invoke)
        })
        .build(context)
        .expect("Unable to open MyMFC")
        .run(|_app, _event| {
            #[cfg(target_os = "macos")]
            if matches!(&_event, tauri::RunEvent::Reopen { .. }) {
                show(_app);
            }
            #[cfg(unix)]
            if let tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } = _event
            {
                // Allow the supervisor to close both gates before the final programmatic exit.
                api.prevent_exit();
                quit(_app);
            }
        });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[cfg(unix)]
    fn quit_cancels_restart_and_escalates_only_for_active_workers() {
        for finished in [true, false] {
            let rig = Rig::new(
                PathBuf::new(),
                File::open("/dev/null").unwrap(),
                Store::open(std::path::Path::new(":memory:")).unwrap(),
            )
            .unwrap();
            rig.live.lock().unwrap().begin(&Config::default()).unwrap();
            rig.request_stop(false, true);
            assert!(rig.restart.load(Ordering::Acquire));
            assert!(rig.begin_quit());
            assert!(!rig.begin_quit());
            assert!(rig.cancelled());
            assert!(!rig.restart.load(Ordering::Acquire));
            assert!(!rig.emergency.load(Ordering::Acquire));
            if finished {
                rig.live.lock().unwrap().finish(None);
            }
            rig.finish_quit(0);
            assert_eq!(rig.emergency.load(Ordering::Acquire), !finished);
        }
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn metal_profile_restores_idle_and_sensor_loss_stops_the_session() {
        let store = Store::open(std::path::Path::new(":memory:")).unwrap();
        let mut config = Config {
            gpu: platform::METAL_ID.into(),
            load: 25,
            ..Default::default()
        };
        config.devices.hybrid = true;
        config.smart.enabled = true;
        store.save(&config).unwrap();
        let rig = Rig::new(PathBuf::new(), File::open("/dev/null").unwrap(), store).unwrap();
        assert!(*rig.config.lock().unwrap() == config);
        assert_eq!(rig.live.lock().unwrap().phase, Phase::Idle);
        rig.live.lock().unwrap().begin(&config).unwrap();
        // Test builds always report an unavailable sensor without accessing IOKit.
        rig.monitor();
        assert!(rig.cancelled());
        assert!(rig.thermal.load(Ordering::Acquire));
        assert!(rig.emergency.load(Ordering::Acquire));
        assert!(!rig.restart.load(Ordering::Acquire));
    }

    #[test]
    #[cfg(unix)]
    fn tray_snapshot_hides_stale_sensors_and_separates_stop_actions() {
        let rig = Rig::new(
            PathBuf::new(),
            File::open("/dev/null").unwrap(),
            Store::open(std::path::Path::new(":memory:")).unwrap(),
        )
        .unwrap();
        assert!(!tray_snapshot(&rig).1);
        #[cfg(target_os = "macos")]
        let (id, compute) = (platform::METAL_ID, "Metal");
        #[cfg(not(target_os = "macos"))]
        let (id, compute) = ("GPU-01234567-89ab-cdef-0123-0123456789ab", "8.9");
        let config = Config {
            gpu: id.into(),
            address: "mfcx1qr0q6mcy33zau35pvz8qnt87z02mzmrp04ehd7n0d4m67rg8c4axwm22jed".into(),
            ..Default::default()
        };
        *rig.config.lock().unwrap() = config.clone();
        assert!(!tray_snapshot(&rig).1);
        *rig.hardware.lock().unwrap() = (
            Instant::now(),
            vec![Gpu {
                uuid: id.into(),
                compute: compute.into(),
                temp: Some(60),
                watts: Some(42.),
                ..Default::default()
            }],
            None,
        );
        assert_eq!(tray_snapshot(&rig).1, platform::MINING_AVAILABLE);
        {
            let mut live = rig.live.lock().unwrap();
            live.begin(&config).unwrap();
            live.phase = Phase::Mining;
            live.rate = Some(1000);
        }
        let (status, start, stop, urgent) = tray_snapshot(&rig);
        assert!(status.contains("GPU · 60 °C · 42 W"));
        assert!(!status.contains(&config.address));
        assert!(!start && stop && urgent);
        rig.hardware.lock().unwrap().0 = Instant::now() - Duration::from_secs(8);
        assert!(!tray_snapshot(&rig).0.contains("GPU"));
        rig.halt(false);
        let (_, start, stop, urgent) = tray_snapshot(&rig);
        assert!(!start && !stop && urgent);
        rig.live.lock().unwrap().finish(None);
        assert!(!tray_snapshot(&rig).1 && !tray_snapshot(&rig).3);
    }
    #[test]
    fn tray_controls() {
        let mut l = Live::default();
        assert_eq!(
            tray_state(&l, &[]),
            ("MyMFC · Idle".to_string(), true, false)
        );
        l.begin(&Config {
            cpu: true,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(
            tray_state(&l, &[]),
            ("MyMFC · Preparing".to_string(), false, true)
        );
        l.phase = Phase::Mining;
        l.rate = Some(55);
        assert_eq!(
            tray_state(&l, &[]),
            (
                "MyMFC · Mining\n55.00 H/s · 0 blocks".to_string(),
                false,
                true
            )
        );
        l.rate = Some(3_090_000_000);
        l.blocks = 1;
        assert_eq!(tray_state(&l, &[]).0, "MyMFC · Mining\n3.09 GH/s · 1 block");
        l.phase = Phase::Synchronizing;
        l.peers = Some(2);
        l.height = Some(250);
        l.target = Some(1000);
        assert_eq!(tray_state(&l, &[]).0, "MyMFC · Synchronizing · 25.0%");
        l.phase = Phase::Stopping;
        assert_eq!(
            tray_state(&l, &[]),
            ("MyMFC · Stopping".to_string(), false, false)
        );
    }
    #[test]
    fn hybrid_devices() {
        let mut c = Config {
            gpu: "GPU-01234567-89ab-cdef-0123-0123456789ab".into(),
            threads: 3,
            ..Default::default()
        };
        c.devices.hybrid = true;
        c.devices
            .extra
            .push("GPU-11111111-2222-3333-4444-555555555555".into());
        c.validate().unwrap();
        assert_eq!(
            (c.node_threads(), c.gpu_ids().count(), c.workload()),
            (3, 2, 50)
        );
        c.devices.extra.push(c.gpu.to_uppercase());
        assert!(c.validate().is_err());
        c.devices.extra.clear();
        c.devices.caps.insert(c.gpu.clone(), 31);
        assert!(c.validate().is_err());
    }
    #[test]
    fn rejects_bad_options() {
        for c in [
            Config {
                load: 101,
                ..Config::default()
            },
            Config {
                limit: 92,
                ..Config::default()
            },
            Config {
                address: "invalid".into(),
                ..Config::default()
            },
        ] {
            assert!(c.validate().is_err());
        }
    }
}
