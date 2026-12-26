use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Schedule {
    pub enabled: bool,
    day: u32,
    night: u32,
    daylight: u32,
    overnight: u32,
}
impl Default for Schedule {
    fn default() -> Self {
        Self {
            enabled: false,
            day: 480,
            night: 1320,
            daylight: 75,
            overnight: 100,
        }
    }
}
impl Schedule {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.day < 1440 && self.night < 1440 && self.day != self.night,
            "Choose two different local start times."
        );
        ensure!(
            [self.daylight, self.overnight]
                .iter()
                .all(|n| matches!(n, 25 | 50 | 75 | 100)),
            "Choose a supported GPU load."
        );
        Ok(())
    }
    fn at(&self, minute: u32, manual: u32) -> u32 {
        if !self.enabled {
            return manual;
        }
        let since_day = (minute + 1440 - self.day) % 1440;
        let length = (self.night + 1440 - self.day) % 1440;
        if since_day < length {
            self.daylight
        } else {
            self.overnight
        }
    }
    pub fn current(&self, manual: u32) -> u32 {
        let mut local = SYSTEMTIME::default();
        // Windows supplies current wall time, including any new local offset.
        unsafe { GetLocalTime(&mut local) };
        self.at(
            u32::from(local.wHour) * 60 + u32::from(local.wMinute),
            manual,
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_boundaries() {
        let mut s = Schedule::default();
        assert_eq!(s.at(480, 25), 25);
        s.enabled = true;
        for (t, v) in [
            (0, 100),
            (479, 100),
            (480, 75),
            (1319, 75),
            (1320, 100),
            (1439, 100),
        ] {
            assert_eq!(s.at(t, 25), v)
        }
        std::mem::swap(&mut s.day, &mut s.night);
        assert_eq!(s.at(0, 25), 75);
        assert_eq!(s.at(480, 25), 100);
        assert_eq!(s.at(1320, 25), 75);
        s.day = s.night;
        assert!(s.validate().is_err());
        s.day = 1440;
        assert!(s.validate().is_err());
        s.day = 30;
        s.overnight = 45;
        assert!(s.validate().is_err());
    }
}
