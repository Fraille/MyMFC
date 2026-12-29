//! Query the desktop only on demand. Never reuse a previous idle reading.
use std::{
    sync::mpsc::{self, SyncSender},
    time::Duration,
};

type Reply = SyncSender<Option<u64>>;

#[cfg(target_os = "linux")]
fn desktop_idle_ms() -> Option<u64> {
    use gtk::gio;
    let bus = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>).ok()?;
    let reply = bus
        .call_sync(
            Some("org.gnome.Mutter.IdleMonitor"),
            "/org/gnome/Mutter/IdleMonitor/Core",
            "org.gnome.Mutter.IdleMonitor",
            "GetIdletime",
            None,
            None,
            gio::DBusCallFlags::NO_AUTO_START,
            150,
            None::<&gio::Cancellable>,
        )
        .ok()?;
    Some(reply.get::<(u64,)>()?.0)
}

#[cfg(target_os = "macos")]
fn quartz_ms(seconds: f64) -> Option<u64> {
    (0.0..=f64::from(u32::MAX))
        .contains(&seconds)
        .then_some((seconds * 1000.0) as u64)
}

#[cfg(target_os = "macos")]
fn desktop_idle_ms() -> Option<u64> {
    #[cfg(not(test))]
    let seconds = {
        unsafe extern "C" {
            fn mymfc_idle_seconds() -> f64;
        }
        // SAFETY: the bridge takes no pointers and returns a scalar interval.
        unsafe { mymfc_idle_seconds() }
    };
    #[cfg(test)]
    let seconds = f64::NAN;
    quartz_ms(seconds)
}

// Connecting to the session bus itself has no timeout. Bound the supervisor's
// wait and keep at most one query in progress and one queued.
fn service(query: fn() -> Option<u64>) -> Option<SyncSender<Reply>> {
    let (send, requests) = mpsc::sync_channel::<Reply>(1);
    std::thread::Builder::new()
        .name("desktop-idle".into())
        .spawn(move || {
            for reply in requests {
                let _ = reply.send(query());
            }
        })
        .ok()?;
    Some(send)
}

fn read(requests: &SyncSender<Reply>, timeout: Duration) -> Option<u32> {
    let (reply, result) = mpsc::sync_channel(1);
    requests.try_send(reply).ok()?;
    let ms = result.recv_timeout(timeout).ok()??;
    (ms / 1000).try_into().ok()
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn idle_seconds() -> Option<u32> {
    use std::sync::OnceLock;
    static SERVICE: OnceLock<Option<SyncSender<Reply>>> = OnceLock::new();
    read(
        SERVICE.get_or_init(|| service(desktop_idle_ms)).as_ref()?,
        Duration::from_millis(200),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[cfg(target_os = "macos")]
    fn quartz_rejects_invalid_intervals() {
        for n in [f64::NAN, f64::INFINITY, -1.0, f64::MAX] {
            assert_eq!(quartz_ms(n), None);
        }
        assert_eq!(quartz_ms(179.999), Some(179999));
        assert_eq!(quartz_ms(180.0), Some(180000));
    }
    #[test]
    fn unknown_and_late_replies_never_grant_idle() {
        let timeout = Duration::from_secs(2);
        assert_eq!(read(&service(|| Some(179999)).unwrap(), timeout), Some(179));
        assert_eq!(read(&service(|| Some(u64::MAX)).unwrap(), timeout), None);
        assert_eq!(read(&service(|| None).unwrap(), timeout), None);
        let (tx, rx) = mpsc::sync_channel(1);
        assert_eq!(read(&tx, Duration::ZERO), None);
        assert!(rx.recv().unwrap().send(Some(600000)).is_err());
        std::thread::spawn(move || rx.recv().unwrap().send(Some(0)).unwrap());
        assert_eq!(read(&tx, timeout), Some(0));
    }
}
