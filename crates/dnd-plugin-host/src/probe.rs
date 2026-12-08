//! What the helper can prove about its own surroundings (EV-1.1b).
//!
//! The parent cannot inspect a running child's descriptors or group from safe Rust, so the helper
//! reports what it observes and the parent refuses the result if the report disagrees with the
//! policy it meant to install. This is observation, not enforcement: it proves the start state,
//! not that the guest cannot open a file later. Real limits need the OS-rights adapter, which
//! this build does not have (unsafe is forbidden workspace-wide).
//!
//! Linux-only; elsewhere the report is absent and the parent does not claim a probe.

use serde::{Deserialize, Serialize};

/// Facts the helper observed about itself at startup.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StartupFacts {
    /// Working directory, as the OS reports it.
    pub cwd: String,
    /// Number of environment entries the process inherited.
    pub env_entries: usize,
    /// Process group id, and the parent's, so the parent can prove they differ.
    pub pgid: i64,
    pub parent_pgid: i64,
    /// Descriptors open at startup.
    pub open_fds: Vec<i32>,
    /// Effective user id.
    pub uid: u32,
}

impl StartupFacts {
    /// Reads the process's own state on Linux; `None` where that is impossible.
    #[must_use]
    pub fn observe() -> Option<Self> {
        #[cfg(target_os = "linux")]
        {
            let cwd = std::env::current_dir().ok()?.to_string_lossy().into_owned();
            let env_entries = std::env::vars_os().count();
            let status = std::fs::read_to_string("/proc/self/status").ok()?;
            let uid = status
                .lines()
                .find_map(|line| line.strip_prefix("Uid:"))
                .and_then(|rest| rest.split_whitespace().next()?.parse().ok())?;
            // `/proc/PID/stat` after the command name: state, ppid, pgrp, session, ...
            let self_stat = std::fs::read_to_string("/proc/self/stat").ok()?;
            let fields: Vec<&str> = self_stat.rsplit(')').next()?.split_whitespace().collect();
            let pgid = fields.get(2)?.parse::<i64>().ok()?;
            let parent_pid = fields.get(1)?.parse::<i64>().ok()?;
            let parent_stat = std::fs::read_to_string(format!("/proc/{parent_pid}/stat")).ok()?;
            let parent_pgid = parent_stat
                .rsplit(')')
                .next()?
                .split_whitespace()
                .nth(2)?
                .parse::<i64>()
                .ok()?;
            // Listing the directory itself opens a descriptor; skip entries that are that
            // directory, so the list describes what the process really inherited.
            let open_fds = std::fs::read_dir("/proc/self/fd")
                .ok()?
                .filter_map(|entry| entry.ok())
                .filter(|entry| {
                    std::fs::read_link(entry.path())
                        .map(|target| target != std::path::Path::new("/proc/self/fd"))
                        .unwrap_or(false)
                })
                .filter_map(|entry| entry.file_name().to_string_lossy().parse::<i32>().ok())
                .collect();
            Some(Self {
                cwd,
                env_entries,
                pgid,
                parent_pgid,
                open_fds,
                uid,
            })
        }
        #[cfg(not(target_os = "linux"))]
        {
            None
        }
    }

    /// Whether the facts satisfy the policy the parent meant to apply.
    ///
    /// `temp_dir` is the working directory the parent chose; the caller passes the same value it
    /// used for `current_dir`. Descriptors 0/1/2 are the pipes; anything else is a leak.
    #[must_use]
    pub fn is_hardened(&self, temp_dir: &std::path::Path) -> bool {
        let expected = temp_dir.to_string_lossy();
        self.cwd == expected
            && self.env_entries == 0
            && self.pgid != self.parent_pgid
            && self.open_fds.iter().all(|fd| (0..=2).contains(fd))
    }
}

#[cfg(test)]
mod tests {
    use super::StartupFacts;

    fn facts() -> StartupFacts {
        StartupFacts {
            cwd: "/tmp".to_owned(),
            env_entries: 0,
            pgid: 42,
            parent_pgid: 41,
            open_fds: vec![0, 1, 2],
            uid: 1000,
        }
    }

    #[test]
    fn a_clean_start_is_hardened() {
        assert!(facts().is_hardened(std::path::Path::new("/tmp")));
    }

    #[test]
    fn each_violation_is_rejected() {
        let temp = std::path::Path::new("/tmp");
        let mut wrong_cwd = facts();
        wrong_cwd.cwd = "/root".to_owned();
        assert!(!wrong_cwd.is_hardened(temp));

        let mut inherited_env = facts();
        inherited_env.env_entries = 3;
        assert!(!inherited_env.is_hardened(temp));

        // Sharing the parent's group means a signal aimed at the parent also reaches the guest.
        let mut shared_group = facts();
        shared_group.parent_pgid = 42;
        assert!(!shared_group.is_hardened(temp));

        let mut leaked = facts();
        leaked.open_fds = vec![0, 1, 2, 7];
        assert!(!leaked.is_hardened(temp));
    }
}
