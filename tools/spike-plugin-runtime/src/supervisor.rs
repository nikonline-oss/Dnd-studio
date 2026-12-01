use std::{
    io::Read,
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use anyhow::{Context, Result};

use crate::{
    corpus::{Case, Mode},
    report::{Config, Outcome, Report, micros},
};

// Always reap even if pipe setup, polling or validation fails.
struct ReapedChild(Child);
impl Drop for ReapedChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn bounded_reader<R: Read + Send + 'static>(
    mut pipe: R,
    limit: usize,
    overflow: Arc<AtomicBool>,
) -> JoinHandle<std::io::Result<Vec<u8>>> {
    thread::spawn(move || {
        let mut kept = Vec::new();
        let mut buffer = [0; 4096];
        loop {
            let count = pipe.read(&mut buffer)?;
            if count == 0 {
                return Ok(kept);
            }
            let remaining = limit.saturating_sub(kept.len());
            kept.extend_from_slice(&buffer[..count.min(remaining)]);
            if count > remaining {
                overflow.store(true, Ordering::Relaxed);
            }
            // Keep draining, without retaining, until the parent reaps the helper.
        }
    })
}

pub fn run(case: Case, mode: Mode) -> Result<Report> {
    let config = Config::default();
    let started = Instant::now();
    let mut child = ReapedChild(
        Command::new(std::env::current_exe()?)
            .args(["--worker", &mode.to_string(), &case.to_string()])
            .env_clear()
            .current_dir(std::env::temp_dir())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("start disposable runtime helper")?,
    );
    let launch_us = micros(started.elapsed());
    let stdout = child.0.stdout.take().context("helper stdout")?;
    let stderr = child.0.stderr.take().context("helper stderr")?;
    let overflow = Arc::new(AtomicBool::new(false));
    let out = bounded_reader(stdout, config.max_output_bytes, Arc::clone(&overflow));
    let err = bounded_reader(stderr, config.max_output_bytes, Arc::clone(&overflow));
    let mut forced = None;
    let status = loop {
        if overflow.load(Ordering::Relaxed) {
            forced = Some(Outcome::OutputLimit);
        } else if started.elapsed() >= Duration::from_millis(config.parent_timeout_ms) {
            forced = Some(Outcome::ParentTimeout);
        }
        if forced.is_some() {
            let _ = child.0.kill();
            break child.0.wait()?;
        }
        if let Some(status) = child.0.try_wait()? {
            break status;
        }
        thread::sleep(Duration::from_millis(2));
    };
    let bytes = out
        .join()
        .map_err(|_| anyhow::anyhow!("stdout reader failed"))??;
    let diagnostics = err
        .join()
        .map_err(|_| anyhow::anyhow!("stderr reader failed"))??;
    // Also check overflow after join: a fast helper may exit before the poll observes it.
    let outcome = if overflow.load(Ordering::Relaxed) {
        Some(Outcome::OutputLimit)
    } else {
        forced.or_else(|| (!status.success()).then_some(Outcome::WorkerExit))
    };
    let mut report = if let Some(outcome) = outcome {
        Report::new(case, mode, config, outcome)
    } else {
        match serde_json::from_slice::<Report>(&bytes) {
            Ok(report)
                if report.matches(case, mode, config)
                    && report
                        .value
                        .as_ref()
                        .is_none_or(|v| v.len() <= config.max_value_bytes)
                    && report.cpu_us.is_none()
                    && report.peak_rss_bytes.is_none() =>
            {
                report
            }
            _ => Report::new(case, mode, config, Outcome::InvalidReport),
        }
    };
    if report.detail.is_none() && !diagnostics.is_empty() {
        report.detail = Some(
            String::from_utf8_lossy(&diagnostics)
                .chars()
                .take(256)
                .collect(),
        );
    }
    report.supervised_wall_us = micros(started.elapsed());
    report.launch_wall_us = Some(launch_us);
    Ok(report)
}
