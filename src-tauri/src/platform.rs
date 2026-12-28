//! Shared types and the compile-time desktop backend. Keep native handles out of IPC.
use serde::Serialize;
#[cfg(any(windows, target_os = "linux"))]
mod nvidia;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(crate) use windows::*;
#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub(crate) use unix::*;

#[derive(Serialize, Clone, Default, Debug)]
pub struct Gpu {
    pub index: u32,
    pub uuid: String,
    pub name: String,
    pub temp: Option<u32>,
    pub watts: Option<f64>,
    pub usage: Option<u32>,
    pub used: Option<u32>,
    pub total: Option<u32>,
    pub driver: String,
    pub compute: String,
}

pub struct LocalTime {
    /// Sunday is zero on both GetLocalTime and localtime_r.
    pub sunday_based_day: u16,
    pub minute: u32,
}
impl LocalTime {
    fn new(day: u16, hour: u16, minute: u16) -> Option<Self> {
        (day < 7 && hour < 24 && minute < 60).then_some(Self {
            sunday_based_day: day,
            minute: u32::from(hour) * 60 + u32::from(minute),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn backup_creation_is_private_and_exclusive() {
        let path = std::env::temp_dir().join(format!(
            "mymfc-exclusive-{}-{}.mymfc",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let file = create_backup(&path).unwrap();
        #[cfg(windows)]
        assert!(std::fs::File::open(&path).is_err());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(file.metadata().unwrap().permissions().mode() & 0o077, 0);
        }
        drop(file);
        let result = create_backup(&path);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(
            result.unwrap_err().kind(),
            std::io::ErrorKind::AlreadyExists
        );
    }
    #[test]
    fn local_clock_boundaries() {
        assert_eq!(LocalTime::new(0, 0, 0).unwrap().minute, 0);
        assert_eq!(LocalTime::new(6, 23, 59).unwrap().minute, 1439);
        assert!(LocalTime::new(7, 0, 0).is_none());
        assert!(LocalTime::new(0, 24, 0).is_none());
        assert!(LocalTime::new(0, 0, 60).is_none());
        assert!(local_time().is_some());
    }
}
