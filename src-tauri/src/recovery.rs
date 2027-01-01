//! Recovery is scoped to one explicitly started session. Unknown errors are fatal.
use anyhow::Result;
use std::{
    fmt,
    time::{Duration, Instant},
};

pub const DELAYS: [u64; 3] = [5, 15, 45];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fault {
    NodeExit,
    GpuExit,
    Rpc,
    Height,
    MissingRate,
    ZeroRate,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NodeExit => "Local node exited unexpectedly",
            Self::GpuExit if cfg!(target_os = "macos") => "Metal worker exited unexpectedly",
            Self::GpuExit => "CUDA worker exited unexpectedly",
            Self::Rpc => "Local node did not respond for 60 seconds",
            Self::Height => "Node is behind and has made no progress for 5 minutes",
            Self::MissingRate => "No fresh hashrate for 45 seconds",
            Self::ZeroRate => "No positive hashrate for 45 seconds",
        })
    }
}
impl std::error::Error for Fault {}

pub fn recover(
    cancelled: impl Fn() -> bool,
    mut run: impl FnMut() -> Result<()>,
    mut pause: impl FnMut(Fault, usize, u64) -> Result<()>,
) -> Result<()> {
    let mut delays = DELAYS.into_iter().enumerate();
    while !cancelled() {
        let Err(error) = run() else { break };
        let Some(&fault) = error.downcast_ref::<Fault>() else {
            return Err(error);
        };
        if cancelled() {
            break;
        }
        let Some((index, delay)) = delays.next() else {
            anyhow::bail!("Recovery limit reached. {fault}. Review Logs before restarting.")
        };
        pause(fault, index + 1, delay)?;
    }
    Ok(())
}

#[derive(Default)]
pub struct Watchdog {
    behind: Option<(u64, Instant)>,
    waiting: Option<Instant>,
}
impl Watchdog {
    pub fn progress(&mut self, at: Instant, height: u64, behind: bool) -> Result<()> {
        if !behind {
            self.behind = None
        } else if let Some((last, since)) = self.behind
            && height == last
        {
            if at.duration_since(since) >= Duration::from_secs(300) {
                return Err(Fault::Height.into());
            }
        } else {
            self.behind = Some((height, at))
        }
        Ok(())
    }
    pub fn rate(&mut self, at: Instant, enabled: bool, rate: Option<u64>) -> Result<()> {
        if !enabled || rate.is_some_and(|r| r > 0) {
            self.waiting = None
        } else if at.duration_since(*self.waiting.get_or_insert(at)) >= Duration::from_secs(45) {
            return Err(if rate == Some(0) {
                Fault::ZeroRate
            } else {
                Fault::MissingRate
            }
            .into());
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    #[test]
    fn limited_retries_and_fatal_errors() {
        let mut calls = 0;
        let mut waits = vec![];
        let result = recover(
            || false,
            || {
                calls += 1;
                Err(Fault::GpuExit.into())
            },
            |_, i, d| {
                waits.push((i, d));
                Ok(())
            },
        );
        assert!(result.unwrap_err().to_string().contains("limit"));
        assert_eq!(calls, 4);
        assert_eq!(waits, [(1, 5), (2, 15), (3, 45)]);
        assert!(
            recover(
                || false,
                || anyhow::bail!("Sensor unavailable"),
                |_, _, _| panic!()
            )
            .is_err()
        );
    }
    #[test]
    fn cancellation_during_backoff_and_success() {
        for cancel in [false, true] {
            let stopped = Cell::new(false);
            let mut calls = 0;
            recover(
                || stopped.get(),
                || {
                    calls += 1;
                    if calls == 1 {
                        Err(Fault::Rpc.into())
                    } else {
                        Ok(())
                    }
                },
                |_, _, _| {
                    stopped.set(cancel);
                    Ok(())
                },
            )
            .unwrap();
            assert_eq!(calls, if cancel { 1 } else { 2 });
        }
    }
    #[test]
    fn stall_requires_continuous_evidence() {
        let t = Instant::now();
        let at = |s| t + Duration::from_secs(s);
        let mut watch = Watchdog::default();
        watch.progress(t, 10, true).unwrap();
        watch.progress(at(290), 11, true).unwrap();
        watch.progress(at(580), 11, false).unwrap();
        watch.progress(at(800), 11, true).unwrap();
        assert!(watch.progress(at(1100), 11, true).is_err());
        for rate in [None, Some(0)] {
            watch.rate(t, true, rate).unwrap();
            watch.rate(at(44), true, Some(1)).unwrap();
            watch.rate(at(100), true, rate).unwrap();
            watch.rate(at(144), false, None).unwrap();
            watch.rate(at(400), true, rate).unwrap();
            assert!(watch.rate(at(445), true, rate).is_err());
            watch.rate(at(446), false, None).unwrap();
        }
    }
}
