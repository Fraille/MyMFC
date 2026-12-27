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
// Index 0 is Monday. Missing overrides inherit the daily times and loads.
#[derive(Default, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Week {
    pub enabled: bool,
    pub days: [Option<Schedule>; 7],
}
impl Week {
    pub fn validate(&self) -> Result<()> {
        for rule in self.days.iter().flatten() {
            rule.validate()?
        }
        Ok(())
    }
    fn rule<'a>(&'a self, daily: &'a Schedule, windows_day: u16) -> &'a Schedule {
        if daily.enabled && self.enabled {
            let index = (usize::from(windows_day) + 6) % 7;
            self.days[index].as_ref().unwrap_or(daily)
        } else {
            daily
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
    pub fn current(&self, week: &Week, manual: u32) -> (u32, bool) {
        let mut local = SYSTEMTIME::default();
        // Windows supplies current wall time, including any new local offset.
        unsafe { GetLocalTime(&mut local) };
        let rule = week.rule(self, local.wDayOfWeek);
        (
            rule.at(
                u32::from(local.wHour) * 60 + u32::from(local.wMinute),
                manual,
            ),
            rule.enabled,
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn weekly_boundaries() {
        let mut daily = Schedule {
            enabled: true,
            ..Schedule::default()
        };
        let mut week = Week {
            enabled: true,
            ..Week::default()
        };
        week.days[0] = Some(Schedule {
            overnight: 25,
            daylight: 50,
            ..daily.clone()
        });
        week.days[5] = Some(Schedule {
            enabled: false,
            ..daily.clone()
        });
        week.days[6] = Some(Schedule {
            day: 1200,
            night: 360,
            daylight: 100,
            overnight: 50,
            ..daily.clone()
        });
        let tests = [
            (0, 1439, 100),
            (1, 0, 25),
            (1, 480, 50),
            (1, 1320, 25),
            (2, 480, 75),
            (6, 500, 25),
            (0, 359, 100),
            (0, 360, 50),
        ];
        for (day, minute, expected) in tests {
            assert_eq!(week.rule(&daily, day).at(minute, 25), expected);
        }
        daily.enabled = false;
        assert_eq!(week.rule(&daily, 1).at(480, 25), 25);
        daily.enabled = true;
        week.enabled = false;
        assert_eq!(week.rule(&daily, 1).at(480, 25), 75);
        week.days[3] = Some(Schedule {
            night: 480,
            ..daily
        });
        assert!(week.validate().is_err());
        assert!(serde_json::from_str::<Week>(r#"{"enabled":true,"days":[]}"#).is_err());
    }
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
