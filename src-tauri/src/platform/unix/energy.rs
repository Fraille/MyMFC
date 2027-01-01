//! Cumulative component counters. Never estimate missing intervals or request privileges.
use std::time::Instant;

#[derive(Default)]
pub struct Meter {
    last: Option<(Instant, Counters)>,
    #[cfg(all(target_os = "macos", not(test)))]
    apple: apple::Source,
}

#[derive(Default)]
struct Counters {
    cpu: Option<f64>,
    gpu: Option<f64>,
}

fn watts(old: Option<f64>, new: Option<f64>, seconds: f64) -> Option<f64> {
    let (old, new) = (old?, new?);
    let power = (new - old) / seconds;
    (old >= 0.0 && seconds > 0.0 && seconds <= 15.0 && power > 0.0 && power < 2000.0)
        .then_some(power)
}

impl Meter {
    pub fn new() -> Self {
        Self::default()
    }

    fn update(&mut self, now: Instant, counters: Counters) -> (Option<(f64, f64)>, Option<f64>) {
        let (Some((before, old)), Some((_, current))) =
            (self.last.replace((now, counters)), self.last.as_ref())
        else {
            return (None, None);
        };
        let seconds = now.duration_since(before).as_secs_f64();
        let cpu = watts(old.cpu, current.cpu, seconds).map(|w| (w, seconds));
        (cpu, watts(old.gpu, current.gpu, seconds))
    }

    pub fn sample(&mut self, cards: &mut [crate::platform::Gpu]) -> Option<(f64, f64)> {
        #[cfg(all(target_os = "linux", not(test)))]
        let counters = Counters {
            cpu: package(std::path::Path::new("/sys/class/powercap")),
            gpu: None,
        };
        #[cfg(all(target_os = "macos", not(test)))]
        let counters = self.apple.read();
        #[cfg(any(test, not(any(target_os = "linux", target_os = "macos"))))]
        let counters = Counters::default();
        let (cpu, gpu) = self.update(Instant::now(), counters);
        #[cfg(target_os = "macos")]
        if let [card] = cards {
            card.watts = gpu;
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (cards, gpu);
        cpu
    }
}

// Only a single unambiguous package domain. Child zones would double count energy.
#[cfg(any(target_os = "linux", test))]
fn package(root: &std::path::Path) -> Option<f64> {
    use std::fs;
    let mut value = None;
    for entry in fs::read_dir(root).ok()? {
        let path = entry.ok()?.path();
        let name = path.file_name()?.to_str()?;
        let Some(id) = name.strip_prefix("intel-rapl:") else {
            continue;
        };
        if id.parse::<u32>().is_err() {
            continue;
        }
        let zone = fs::read_to_string(path.join("name")).ok()?;
        if !zone.trim().starts_with("package-") {
            continue;
        }
        if value.is_some() || zone.trim() != "package-0" {
            return None;
        }
        let uj = fs::read_to_string(path.join("energy_uj"))
            .ok()?
            .trim()
            .parse::<u64>()
            .ok()?;
        value = Some(uj as f64 / 1_000_000.0);
    }
    value
}

#[cfg(all(target_os = "macos", not(test)))]
mod apple {
    use super::Counters;
    use std::ffi::c_void;
    unsafe extern "C" {
        fn mymfc_energy_open() -> *mut c_void;
        fn mymfc_energy_read(source: *mut c_void, cpu: *mut f64, gpu: *mut f64);
        fn mymfc_energy_close(source: *mut c_void);
    }
    pub(super) struct Source(*mut c_void);
    impl Default for Source {
        fn default() -> Self {
            // SAFETY: creates a session-local opaque handle or null.
            Self(unsafe { mymfc_energy_open() })
        }
    }
    impl Source {
        pub(super) fn read(&mut self) -> Counters {
            let (mut cpu, mut gpu) = (f64::NAN, f64::NAN);
            if !self.0.is_null() {
                // SAFETY: live handle, exclusive references valid throughout the call.
                unsafe { mymfc_energy_read(self.0, &mut cpu, &mut gpu) };
            }
            Counters {
                cpu: cpu.is_finite().then_some(cpu),
                gpu: gpu.is_finite().then_some(gpu),
            }
        }
    }
    impl Drop for Source {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: this is the sole owner of the retained handle.
                unsafe { mymfc_energy_close(self.0) };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_intervals_reject_gaps_and_reset() {
        let mut meter = Meter::new();
        let t = Instant::now();
        let mut read = |s, cpu, gpu| {
            meter.update(t + std::time::Duration::from_secs(s), Counters { cpu, gpu })
        };
        assert_eq!(read(0, Some(10.), Some(10.)), (None, None));
        assert_eq!(read(5, Some(60.), Some(30.)), (Some((10., 5.)), Some(4.)));
        assert_eq!(read(10, Some(1.), None), (None, None));
        assert_eq!(read(15, Some(11.), Some(40.)), (Some((2., 5.)), None));
        assert_eq!(read(31, Some(41.), Some(50.)), (None, None));
        assert_eq!(watts(Some(0.), Some(f64::NAN), 5.), None);
    }
    #[test]
    fn package_only_fixture() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("mymfc-rapl-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let p = root.join("intel-rapl:0");
        fs::create_dir(&p).unwrap();
        fs::write(p.join("name"), "package-0\n").unwrap();
        assert_eq!(package(&root), None);
        fs::write(p.join("energy_uj"), "1500000\n").unwrap();
        fs::create_dir(root.join("intel-rapl:0:0")).unwrap();
        assert_eq!(package(&root), Some(1.5));
        let second = root.join("intel-rapl:1");
        fs::create_dir(&second).unwrap();
        fs::write(second.join("name"), "package-1").unwrap();
        assert_eq!(package(&root), None);
        fs::remove_dir_all(root).unwrap();
    }
}
