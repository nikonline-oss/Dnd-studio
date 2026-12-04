//! Admission: bounded concurrency, backpressure and the restart budget.
//!
//! Saturation is a refusal, never an unbounded spawn. A guest that keeps failing exhausts the
//! restart budget and the host cools down, so a broken bundle cannot turn into a restart storm.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::error::HostError;

/// Concurrency limits for one host instance.
#[derive(Debug)]
pub struct Admission {
    state: Arc<Mutex<Counters>>,
    global_slots: usize,
    campaign_slots: usize,
}

#[derive(Debug, Default)]
struct Counters {
    global: usize,
    campaigns: BTreeMap<String, usize>,
}

/// One occupied slot. Dropping it frees capacity even when the invocation failed.
#[derive(Debug)]
pub struct Permit {
    state: Arc<Mutex<Counters>>,
    campaign: String,
}

impl Admission {
    /// Creates admission with the resolved global and per-campaign limits.
    pub fn new(global_slots: usize, campaign_slots: usize) -> Self {
        Self {
            state: Arc::new(Mutex::new(Counters::default())),
            global_slots,
            campaign_slots,
        }
    }

    /// Takes a slot for `campaign` or reports backpressure.
    pub fn try_enter(&self, campaign: &str) -> Result<Permit, HostError> {
        let mut counters = self
            .state
            .lock()
            .map_err(|_| HostError::Io("admission state is poisoned".to_owned()))?;
        let used = counters.campaigns.get(campaign).copied().unwrap_or(0);
        if used >= self.campaign_slots || counters.global >= self.global_slots {
            return Err(HostError::Backpressure);
        }
        counters.global += 1;
        *counters.campaigns.entry(campaign.to_owned()).or_insert(0) += 1;
        Ok(Permit {
            state: Arc::clone(&self.state),
            campaign: campaign.to_owned(),
        })
    }

    /// Current number of occupied slots, for diagnostics and tests.
    pub fn occupied(&self) -> usize {
        self.state.lock().map(|state| state.global).unwrap_or(0)
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        if let Ok(mut counters) = self.state.lock() {
            counters.global = counters.global.saturating_sub(1);
            if let Some(used) = counters.campaigns.get_mut(&self.campaign) {
                *used = used.saturating_sub(1);
                if *used == 0 {
                    counters.campaigns.remove(&self.campaign);
                }
            }
        }
    }
}

/// Helper failures inside a window, with a cooldown once the budget is exhausted.
#[derive(Debug)]
pub struct RestartWindow {
    max: u32,
    window: Duration,
    cooldown: Duration,
    state: Mutex<RestartState>,
}

#[derive(Debug, Default)]
struct RestartState {
    failures: Vec<Instant>,
    until: Option<Instant>,
}

impl RestartWindow {
    /// `max` failures per `window_ms`, then a pause of `cooldown_ms`.
    pub fn new(max: u32, window_ms: u64, cooldown_ms: u64) -> Self {
        Self {
            max,
            window: Duration::from_millis(window_ms),
            cooldown: Duration::from_millis(cooldown_ms),
            state: Mutex::new(RestartState::default()),
        }
    }

    /// Refuses the invocation while the host is cooling down.
    pub fn check(&self, now: Instant) -> Result<(), HostError> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| HostError::Io("restart state is poisoned".to_owned()))?;
        if let Some(until) = state.until {
            if now < until {
                return Err(HostError::Cooldown);
            }
            state.until = None;
            state.failures.clear();
        }
        prune(&mut state.failures, now, self.window);
        Ok(())
    }

    /// Records a helper failure and starts the cooldown when the budget is spent.
    pub fn record_failure(&self, now: Instant) {
        if let Ok(mut state) = self.state.lock() {
            state.failures.push(now);
            prune(&mut state.failures, now, self.window);
            if state.failures.len() >= usize::try_from(self.max).unwrap_or(usize::MAX) {
                state.until = Some(now + self.cooldown);
                state.failures.clear();
            }
        }
    }

    /// Whether a cooldown is currently active.
    pub fn is_cooling_down(&self, now: Instant) -> bool {
        self.state
            .lock()
            .map(|state| state.until.is_some_and(|until| now < until))
            .unwrap_or(false)
    }
}

fn prune(failures: &mut Vec<Instant>, now: Instant, window: Duration) {
    failures.retain(|at| now.duration_since(*at) <= window);
}
