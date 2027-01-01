use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub enabled: bool,
    active: u32,
    minutes: u32,
    margin: u32,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            enabled: false,
            active: 50,
            minutes: 3,
            margin: 10,
        }
    }
}
impl Policy {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            matches!(self.active, 25 | 50 | 75 | 100)
                && (1..=30).contains(&self.minutes)
                && (5..=20).contains(&self.margin),
            "Invalid Smart Mining preferences"
        );
        Ok(())
    }
}
#[derive(Default)]
pub struct Controller {
    thermal: Option<(u32, Instant)>,
}
#[derive(Serialize)]
pub struct Decision {
    pub load: u32,
    pub reason: &'static str,
}
impl Controller {
    // Called only by the GPU supervisor after the independent safety check.
    pub fn decide(
        &mut self,
        p: &Policy,
        base: u32,
        limit: u32,
        temp: u32,
        idle: Option<u32>,
        now: Instant,
    ) -> Decision {
        if !p.enabled {
            self.thermal = None;
            return Decision {
                load: base,
                reason: "Manual",
            };
        }
        let active = idle.is_none_or(|s| s < p.minutes * 60);
        let ceiling = if active { base.min(p.active) } else { base };
        let target = limit.saturating_sub(p.margin);
        let mut cap = self.thermal.map_or(100, |(n, _)| n);
        if self
            .thermal
            .is_none_or(|(_, at)| now.duration_since(at) >= Duration::from_secs(15))
        {
            if temp >= target {
                cap = cap.min(ceiling).saturating_sub(25).max(25);
                self.thermal = Some((cap, now));
            } else if temp + 3 <= target && cap < 100 {
                cap += 25;
                self.thermal = (cap < 100).then_some((cap, now));
            }
        }
        let reason = if self.thermal.is_some() && cap <= ceiling {
            "Cooling"
        } else if idle.is_none() {
            "Activity unknown"
        } else if active {
            if cfg!(target_os = "macos") {
                "Mac in use"
            } else {
                "PC in use"
            }
        } else {
            if cfg!(target_os = "macos") {
                "Mac idle"
            } else {
                "PC idle"
            }
        };
        Decision {
            load: ceiling.min(cap),
            reason,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn activity_caps_the_schedule_without_raising_it() {
        let mut p = Policy::default();
        let mut c = Controller::default();
        let t = Instant::now();
        assert_eq!(c.decide(&p, 100, 82, 78, Some(0), t).load, 100);
        p.enabled = true;
        for (base, idle, expected) in [
            (100, None, 50),
            (75, Some(179), 50),
            (75, Some(180), 75),
            (75, None, 50),
            (25, Some(0), 25),
            (100, Some(0), 50),
        ] {
            assert_eq!(c.decide(&p, base, 82, 60, idle, t).load, expected);
        }
        p.active = 77;
        assert!(p.validate().is_err());
    }
    #[test]
    fn temperature_steps_down_then_recovers_with_hysteresis() {
        let p = Policy {
            enabled: true,
            ..Policy::default()
        };
        let mut c = Controller::default();
        let t = Instant::now();
        for (seconds, temp, load) in [
            (0, 72, 75),
            (14, 76, 75),
            (15, 73, 50),
            (30, 75, 25),
            (45, 75, 25),
            (60, 70, 25),
            (61, 69, 50),
            (76, 66, 75),
            (91, 64, 100),
        ] {
            assert_eq!(
                c.decide(
                    &p,
                    100,
                    82,
                    temp,
                    Some(500),
                    t + Duration::from_secs(seconds)
                )
                .load,
                load
            );
        }
    }
}
