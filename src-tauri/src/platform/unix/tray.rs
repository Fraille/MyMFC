//! AppIndicator availability is a property of the current session, not the saved preference.
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Status {
    confirmed: Option<Instant>,
    pub hidden: bool,
}

impl Status {
    pub(super) fn update(&mut self, registered: bool, now: Instant) {
        self.confirmed = registered.then_some(now);
    }

    pub fn available(&self, now: Instant) -> bool {
        self.confirmed
            .is_some_and(|at| now.duration_since(at) < Duration::from_secs(6))
    }

    fn restore(&self, now: Instant) -> bool {
        self.hidden && !self.available(now)
    }
}

pub fn id() -> String {
    format!("mymfc_{}", std::process::id())
}

// tray-icon prefixes the ID with "tray-icon tray app ". Ayatana replaces
// non-alphanumeric characters with underscores. GNOME reports the path alone,
// other watchers include the unique D-Bus owner before the path.
fn registered(host: bool, owner: &str, items: &[String]) -> bool {
    let path = format!("/org/ayatana/NotificationItem/tray_icon_tray_app_{}", id());
    host && items
        .iter()
        .any(|item| item == &path || item.strip_prefix(owner) == Some(path.as_str()))
}

#[cfg(target_os = "linux")]
fn probe() -> Option<(bool, bool)> {
    use gtk::{gio, glib::variant::ToVariant};
    const WATCHER: &str = "org.kde.StatusNotifierWatcher";
    let bus = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>).ok()?;
    let reply = bus
        .call_sync(
            Some(WATCHER),
            "/StatusNotifierWatcher",
            "org.freedesktop.DBus.Properties",
            "GetAll",
            Some(&(WATCHER,).to_variant()),
            Some(gtk::glib::VariantTy::new("(a{sv})").ok()?),
            gio::DBusCallFlags::NO_AUTO_START,
            750,
            None::<&gio::Cancellable>,
        )
        .ok()?;
    registration(&reply, &bus.unique_name()?)
}

#[cfg(target_os = "linux")]
fn registration(reply: &gtk::glib::Variant, owner: &str) -> Option<(bool, bool)> {
    use std::collections::HashMap;
    let (properties,) = reply.get::<(HashMap<String, gtk::glib::Variant>,)>()?;
    let host = properties
        .get("IsStatusNotifierHostRegistered")?
        .get::<bool>()?;
    let items = properties
        .get("RegisteredStatusNotifierItems")?
        .get::<Vec<String>>()?;
    Some((host, registered(host, owner, &items)))
}

#[cfg(target_os = "linux")]
pub fn start(app: &tauri::AppHandle) {
    use crate::Rig;
    use gtk::{gdk, glib, prelude::*};
    use std::{
        sync::{Arc, atomic::Ordering},
        thread,
    };
    use tauri::Manager;

    let rig = app.state::<Arc<Rig>>().inner().clone();
    // GTK can iconify without a resize event.
    if let Some(window) = app.get_webview_window("main")
        && let Ok(native) = window.gtk_window()
    {
        let state = rig.clone();
        native.connect_window_state_event(move |window, event| {
            if event.changed_mask().contains(gdk::WindowState::ICONIFIED)
                && event
                    .new_window_state()
                    .contains(gdk::WindowState::ICONIFIED)
            {
                state.wallet_epoch.fetch_add(1, Ordering::Relaxed);
                if state.use_tray() {
                    state.tray.lock().unwrap().hidden = true;
                    window.hide();
                }
            }
            glib::Propagation::Proceed
        });
    }

    // The tray backend dynamically loads this library. An unpacked app may
    // lack the Ubuntu package dependency. Keep the main window usable.
    if !std::path::Path::new("/usr/lib/x86_64-linux-gnu/libayatana-appindicator3.so.1").is_file() {
        return;
    }
    let handle = app.clone();
    let state = rig.clone();
    // Independent of the bus worker so even a stalled connection expires.
    glib::timeout_add_local(Duration::from_secs(1), move || {
        if state.exiting.load(Ordering::Acquire) {
            return glib::ControlFlow::Break;
        }
        if state.tray.lock().unwrap().restore(Instant::now()) {
            crate::show(&handle);
        }
        glib::ControlFlow::Continue
    });
    let handle = app.clone();
    thread::spawn(move || {
        let mut installed = false;
        while !rig.exiting.load(Ordering::Acquire) {
            let (host, ours) = probe().unwrap_or_default();
            rig.tray
                .lock()
                .unwrap()
                .update(installed && ours, Instant::now());
            if host && !installed {
                if crate::install_tray(&handle).is_err() {
                    return;
                }
                installed = true;
            }
            thread::sleep(Duration::from_secs(2));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn watcher_requires_both_properties_with_expected_types() {
        use gtk::glib::variant::ToVariant;
        let mut props = std::collections::HashMap::from([
            ("IsStatusNotifierHostRegistered", true.to_variant()),
            (
                "RegisteredStatusNotifierItems",
                Vec::<String>::new().to_variant(),
            ),
        ]);
        assert_eq!(
            registration(&(&props,).to_variant(), ":1.2"),
            Some((true, false))
        );
        props.insert("RegisteredStatusNotifierItems", false.to_variant());
        assert_eq!(registration(&(&props,).to_variant(), ":1.2"), None);
        props.remove("IsStatusNotifierHostRegistered");
        assert_eq!(registration(&(&props,).to_variant(), ":1.2"), None);
    }

    #[test]
    fn require_host_and_our_registration() {
        let path = format!(
            "/org/ayatana/NotificationItem/tray_icon_tray_app_mymfc_{}",
            std::process::id()
        );
        let items = [format!(":1.25{path}")];
        assert!(!registered(false, ":1.25", &items));
        assert!(!registered(true, ":1.2", &items));
        assert!(!registered(true, ":1.25", &[]));
        assert!(registered(true, ":1.25", &items));
        assert!(registered(true, ":1.25", &[path]));
    }

    #[test]
    fn restore_only_tray_hidden_windows_when_watcher_disappears_or_stalls() {
        let now = Instant::now();
        let mut status = Status::default();
        assert!(!status.available(now));
        assert!(!status.restore(now));
        status.update(true, now);
        status.hidden = true;
        assert!(!status.restore(now + Duration::from_secs(5)));
        assert!(status.restore(now + Duration::from_secs(6)));
        status.update(false, now);
        assert!(status.restore(now));
        status.hidden = false;
        assert!(!status.restore(now));
    }
}
