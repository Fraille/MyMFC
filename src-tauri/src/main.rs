#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod mining;
mod network;
mod platform;
mod recovery;
mod schedule;
mod storage;
use anyhow::{Result, ensure};
use mining::{Live, Phase};
use platform::{Gpu, Job};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    path::PathBuf,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use storage::Store;
use tauri::{Manager, State, menu::MenuBuilder, tray::TrayIconBuilder};

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
struct Config {
    #[serde(default)]
    cpu: bool,
    #[serde(default)]
    schedule: schedule::Schedule,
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
            cpu: false,
            schedule: Default::default(),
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
impl Config {
    fn node_threads(&self) -> u32 {
        if self.cpu { self.threads } else { 0 }
    }
    fn workload(&self) -> u32 {
        if self.cpu {
            self.threads
        } else {
            self.schedule.current(self.load)
        }
    }
    fn validate(&self) -> Result<()> {
        ensure!(
            self.threads > 0 && self.threads <= 65535,
            "Invalid CPU thread count"
        );
        self.schedule.validate()?;
        if !self.address.is_empty() {
            network::account(&self.address)?;
        }
        ensure!(
            self.gpu.is_empty()
                || (self.gpu.starts_with("GPU-")
                    && self.gpu.len() == 40
                    && self.gpu[4..]
                        .chars()
                        .all(|c| c.is_ascii_hexdigit() || c == '-')),
            "Invalid GPU identifier"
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
    exiting: AtomicBool,
    console_request: AtomicU32,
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
    fn components(&self) -> PathBuf {
        self.root.join("components/1.10.2")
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
        let unsafe_temp =
            hw.1.iter()
                .find(|d| d.uuid == c.gpu)
                .and_then(|d| d.temp)
                .is_none_or(|t| t >= c.limit);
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
    let workload = rig.config.lock().unwrap().workload();
    let l = rig.live.lock().unwrap();
    json!({"consoleRequest":rig.console_request.load(Ordering::Relaxed),"workload":workload,"capacity":capacity(),"live":&*l,"devices":hw.1,"sensorError":hw.2})
}
#[tauri::command]
fn configuration(rig: App) -> Value {
    json!({"settings":&*rig.config.lock().unwrap(),"root":rig.root})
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
    let mut current = rig.config.lock().unwrap();
    if config.cpu && config.threads > capacity() {
        return Err(format!("Choose between 1 and {} CPU threads.", capacity()));
    }
    let mut allowed = current.clone();
    allowed.load = config.load;
    allowed.schedule = config.schedule.clone();
    if rig.live.lock().unwrap().active() && allowed != config {
        return Err("Only GPU load and schedule can change during a session.".into());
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
    let rig = rig.inner().clone();
    let config = rig.config.lock().unwrap();
    network::account(&config.address).map_err(|e| e.to_string())?;
    if config.cpu && config.threads > capacity() {
        return Err(format!("Choose between 1 and {} CPU threads.", capacity()));
    }
    if !config.cpu && config.gpu.is_empty() {
        return Err("Choose an NVIDIA GPU.".into());
    }
    let mut l = rig.live.lock().unwrap();
    if rig.exiting.load(Ordering::Acquire) {
        return Err("MyMFC is closing.".into());
    }
    l.begin(config.cpu).map_err(|e| e.to_string())?;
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
            live.begin(c.cpu).expect("Restart follows successful stop");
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
    if rig.exiting.swap(true, Ordering::AcqRel) {
        return;
    }
    rig.halt(false);
    let handle = app.clone();
    thread::spawn(move || {
        for _ in 0..200 {
            if !rig.live.lock().unwrap().active() {
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
        rig.halt(true);
        handle.exit(0);
    });
}
fn show(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}
fn tray_state(l: &Live) -> (String, bool, bool) {
    let rate = l
        .rate
        .filter(|_| l.phase == Phase::Mining)
        .map(|n| format!(" · {n} H/s"))
        .unwrap_or_default();
    (
        format!("MyMFC · {:?}{rate}", l.phase),
        !l.active(),
        l.active() && l.phase != Phase::Stopping,
    )
}
fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let root = app.path().app_local_data_dir()?;
            fs::create_dir_all(&root)?;
            let lock = File::options()
                .create(true)
                .truncate(false)
                .write(true)
                .open(root.join("instance.lock"))?;
            lock.try_lock().map_err(|_| "MyMFC is already running")?;
            let store = Store::open(&root.join("history.sqlite"))?;
            let c = store.config()?;
            let rig = Arc::new(Rig {
                exiting: AtomicBool::new(false),
                console_request: AtomicU32::new(0),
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
            });
            app.manage(rig.clone());
            thread::spawn(move || {
                loop {
                    rig.monitor();
                    thread::sleep(Duration::from_secs(2))
                }
            });
            let start_item =
                tauri::menu::MenuItem::with_id(app, "start", "Start mining", true, None::<&str>)?;
            let stop_item =
                tauri::menu::MenuItem::with_id(app, "normal", "Stop mining", false, None::<&str>)?;
            let menu = MenuBuilder::new(app)
                .text("show", "Show MyMFC")
                .text("logs", "Open mining logs")
                .separator()
                .item(&start_item)
                .item(&stop_item)
                .text("stop", "Emergency stop")
                .separator()
                .text("exit", "Stop and quit")
                .build()?;
            let tray = TrayIconBuilder::new()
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
                })
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("MyMFC")
                .menu(&menu)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show(app),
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
                let mut previous = None;
                loop {
                    let current = tray_state(&state.live.lock().unwrap());
                    if previous.as_ref() != Some(&current) {
                        let _ = tray.set_tooltip(Some(&current.0));
                        let _ = start_item.set_enabled(current.1);
                        let _ = stop_item.set_enabled(current.2);
                        previous = Some(current);
                    }
                    thread::sleep(Duration::from_secs(1));
                }
            });
            Ok(())
        })
        .on_window_event(|w, event| {
            if matches!(event, tauri::WindowEvent::Resized(_))
                && w.is_minimized().unwrap_or(false)
                && w.state::<Arc<Rig>>().config.lock().unwrap().tray
            {
                let _ = w.hide();
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let rig = w.state::<Arc<Rig>>();
                if rig.config.lock().unwrap().tray {
                    api.prevent_close();
                    let _ = w.hide();
                } else {
                    api.prevent_close();
                    quit(w.app_handle());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            configuration,
            integrity,
            save,
            public_data,
            history,
            clear_logs,
            start,
            stop,
            external
        ])
        .run(tauri::generate_context!())
        .expect("Unable to open MyMFC");
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tray_controls() {
        let mut l = Live::default();
        assert_eq!(tray_state(&l), ("MyMFC · Idle".to_string(), true, false));
        l.begin(true).unwrap();
        assert_eq!(
            tray_state(&l),
            ("MyMFC · Preparing".to_string(), false, true)
        );
        l.phase = Phase::Mining;
        l.rate = Some(55);
        assert_eq!(
            tray_state(&l),
            ("MyMFC · Mining · 55 H/s".to_string(), false, true)
        );
        l.phase = Phase::Stopping;
        assert_eq!(
            tray_state(&l),
            ("MyMFC · Stopping".to_string(), false, false)
        );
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
