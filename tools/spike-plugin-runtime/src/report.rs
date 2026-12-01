use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::corpus::{Case, Mode};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub vm_memory_bytes: usize,
    pub stack_bytes: usize,
    pub interrupt_ms: u64,
    pub parent_timeout_ms: u64,
    pub max_output_bytes: usize,
    pub max_value_bytes: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            vm_memory_bytes: 8 * 1024 * 1024,
            stack_bytes: 256 * 1024,
            interrupt_ms: 100,
            parent_timeout_ms: 2000,
            max_output_bytes: 16 * 1024,
            max_value_bytes: 4096,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Ok,
    GuestException,
    Interrupt,
    MemoryLimit,
    StackLimit,
    OutputLimit,
    ParentTimeout,
    WorkerExit,
    InvalidReport,
    HostError,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Report {
    pub version: u8,
    pub case: Case,
    pub mode: Mode,
    pub config: Config,
    pub outcome: Outcome,
    pub value: Option<String>,
    pub detail: Option<String>,
    pub vm_wall_us: Option<u64>,
    // Post-evaluation sample, not a peak, RSS or CPU measurement.
    pub sampled_vm_bytes: Option<i64>,
    // Includes spawn, thread setup, pipe handling and reaping; not guest CPU time.
    pub supervised_wall_us: u64,
    pub launch_wall_us: Option<u64>,
    pub helper_setup_wall_us: Option<u64>,
    pub cpu_us: Option<u64>,
    pub peak_rss_bytes: Option<u64>,
    pub platform: String,
}

impl Report {
    pub fn new(case: Case, mode: Mode, config: Config, outcome: Outcome) -> Self {
        Self {
            version: 1,
            case,
            mode,
            config,
            outcome,
            value: None,
            detail: None,
            vm_wall_us: None,
            sampled_vm_bytes: None,
            supervised_wall_us: 0,
            launch_wall_us: None,
            helper_setup_wall_us: None,
            cpu_us: None,
            peak_rss_bytes: None,
            platform: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        }
    }

    pub fn matches(&self, case: Case, mode: Mode, config: Config) -> bool {
        self.version == 1 && self.case == case && self.mode == mode && self.config == config
    }
}

pub fn micros(duration: Duration) -> u64 {
    u64::try_from(duration.as_micros()).unwrap_or(u64::MAX)
}
