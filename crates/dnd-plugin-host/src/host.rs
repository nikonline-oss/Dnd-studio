//! The host side of the boundary: spawn, feed, supervise, fence.
//!
//! One invocation is one disposable helper process. The host writes a single bounded request
//! frame, reads exactly one bounded report, and enforces an independent supervision deadline so
//! that a guest which ignores its own wall limit still cannot hold the caller. Every failure
//! path reaps the child and joins the pipe readers.
//!
//! Deliberate gap: this slice does not install OS rights restrictions (that needs the unsafe
//! exception and `libc` of the OS-rights slice), so only [`ExecutionTrust::InternalFixtures`] can
//! be executed and the helper is never allowed to spawn descendants. Process-tree termination and
//! a verified rights probe belong to EV-1.1b.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use sha2::{Digest, Sha256};

use crate::admission::{Admission, RestartBudgets};
use crate::budget::{HostPolicy, ResolvedPolicy};
use crate::error::HostError;
use crate::fencing::{GuestReport, InvocationId, REQUEST_VERSION};
use crate::frame::{self, FrameError, GuestBudget, RequestFrame, SdkSnapshot};
use crate::outcome::GuestOutcome;
use crate::profile::PROFILE_ID;
use crate::sdk::{SdkEffects, validate_effects, validate_effects_budget};
use crate::source::{AllowedSource, ExecutionTrust, hash_hex};
use crate::store::{self, PluginNamespace};

/// How often the host checks cancellation, the deadline and child exit.
const POLL_INTERVAL: Duration = Duration::from_millis(2);

/// How long the host waits for the pipe readers after the helper is gone.
///
/// A helper that leaves a descendant holding its stdout would otherwise block the caller forever.
/// This slice does not kill process trees (that needs the OS-rights adapter), so a leaked reader
/// is bounded in time here and reported instead of hanging.
const READER_GRACE: Duration = Duration::from_millis(500);

/// Upper bound on campaigns whose restart budget is tracked at once.
const MAX_TRACKED_CAMPAIGNS: usize = 256;

/// File name of the helper binary next to the application executable.
pub fn helper_file_name() -> &'static str {
    if cfg!(windows) {
        "dnd-plugin-helper.exe"
    } else {
        "dnd-plugin-helper"
    }
}

/// Where to find the helper binary.
#[derive(Clone, Debug)]
pub enum HelperLocation {
    /// Next to the current executable, which is how a packaged application ships it.
    BesideParent,
    /// An explicit path, used by tests and by packaging that moves the helper elsewhere.
    Explicit(PathBuf),
}

impl HelperLocation {
    /// Resolves the path without checking that it exists.
    pub fn path(&self) -> Result<PathBuf, HostError> {
        match self {
            Self::Explicit(path) => Ok(path.clone()),
            Self::BesideParent => {
                let exe = std::env::current_exe()
                    .map_err(|error| HostError::HelperUnavailable(error.to_string()))?;
                let dir = exe.parent().ok_or_else(|| {
                    HostError::HelperUnavailable(
                        "the current executable has no directory".to_owned(),
                    )
                })?;
                Ok(dir.join(helper_file_name()))
            }
        }
    }
}

/// A cancellation flag a caller can trip from another thread.
#[derive(Clone, Debug, Default)]
pub struct CancelHandle(Arc<AtomicBool>);

impl CancelHandle {
    /// A fresh, not cancelled handle.
    pub fn new() -> Self {
        Self::default()
    }

    /// Requests cancellation. The supervisor kills the helper at its next poll.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Whether cancellation was requested.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// What the caller lets the guest read through the Prelude SDK (ADR-0067).
///
/// `view` is expected to be already filtered for this caller's audience (ADR-0049): the host
/// frames it, freezes it and hands it over, but does not decide what belongs in it. `store` holds
/// the committed rows of the source's own namespace; a caller that passes another namespace's
/// rows hands them to the guest, so this is the caller's boundary as well.
#[derive(Clone, Debug, Default)]
pub struct SdkInput<'a> {
    /// JSON object text exposed as a frozen `ctx.view`. Absent means an empty object.
    pub view: Option<&'a str>,
    /// Committed store rows of the source's namespace. Absent means an empty namespace.
    pub store: Option<&'a BTreeMap<String, Value>>,
    /// Entropy for `ctx.dice.roll` (ADR-0074), derived by the caller from a host secret and the
    /// invocation identity. Absent keeps `ctx.dice.roll` refused with `rng_unavailable`.
    pub dice_pad: Option<&'a [u8]>,
}

/// One invocation to run.
#[derive(Debug)]
pub struct InvokeRequest<'a> {
    /// Campaign scope used for admission. Never sent to the guest.
    pub campaign: &'a str,
    /// Monotonic attempt number for this intent.
    pub attempt: u64,
    /// Source allowed to run.
    pub source: &'a AllowedSource,
    /// Immutable input handed to the guest.
    pub input: &'a str,
    /// Snapshot and committed rows the Prelude SDK exposes.
    pub sdk: SdkInput<'a>,
    /// Cancellation flag.
    pub cancel: CancelHandle,
}

/// A successful supervision with a classified guest result.
#[derive(Clone, Debug)]
pub struct HostOutcome {
    /// Classified guest outcome.
    pub outcome: GuestOutcome,
    /// Value within the output budget, if any.
    pub value: Option<String>,
    /// Short diagnostic detail from the helper, if any.
    pub detail: Option<String>,
    /// Staged effects, validated against the namespace and the committed rows.
    ///
    /// Nothing has been committed: applying this batch to the campaign is EV-1.3, and it must
    /// re-check the same rows under the authoritative transaction. An empty batch means the guest
    /// staged nothing or the invocation was refused.
    pub effects: SdkEffects,
    /// Retained stderr, bounded by the policy.
    pub stderr: String,
    /// Supervision wall time in milliseconds.
    pub wall_ms: u64,
}

/// Bounded helper-process supervisor.
#[derive(Debug)]
pub struct Host {
    policy: ResolvedPolicy,
    /// Whether a run requires the helper's startup facts to show a clean start (EV-1.1b).
    hardened_startup: bool,
    admission: Admission,
    restarts: RestartBudgets,
    helper: HelperLocation,
    /// Fingerprint of the pad used for each `(campaign, attempt)` seen by this host.
    ///
    /// A retry of the same intent must roll the same faces: if the same key arrives with a
    /// different pad, a guest could throw away an unfavourable roll and get a fresh one. This is
    /// the in-process half of that guarantee; the durable half is a pad derived from a persisted
    /// secret, which is the adapter's job.
    dice_pads: Mutex<BTreeMap<(String, u64), [u8; 32]>>,
}

impl Host {
    /// Builds a host from a validated policy.
    pub fn new(policy: HostPolicy, helper: HelperLocation) -> Result<Self, HostError> {
        let policy = policy.resolve()?;
        Ok(Self {
            hardened_startup: false,
            admission: Admission::new(policy.global_slots, policy.per_campaign_slots),
            restarts: RestartBudgets::new(
                policy.restarts_per_window,
                policy.window_ms,
                policy.cooldown_ms,
                MAX_TRACKED_CAMPAIGNS,
            ),
            policy,
            helper,
            dice_pads: Mutex::new(BTreeMap::new()),
        })
    }

    /// Requires a clean startup probe before accepting any result.
    ///
    /// Off by default: this build cannot close inherited descriptors (that needs the OS-rights
    /// adapter), so requiring it would refuse every run. Turning it on is how EV-1.1b will gate
    /// package execution once the adapter exists.
    #[must_use]
    pub fn require_hardened_startup(mut self) -> Self {
        self.hardened_startup = true;
        self
    }

    /// The budgets this host enforces.
    pub fn policy(&self) -> &ResolvedPolicy {
        &self.policy
    }

    /// Occupied admission slots, for diagnostics and tests.
    pub fn occupied(&self) -> usize {
        self.admission.occupied()
    }

    /// Refuses a retry that brings different entropy for an attempt already seen.
    ///
    /// Bounded like the restart budget: the oldest key is dropped when the map is full, so a long
    /// session cannot grow it without limit. Losing an entry only weakens the guard for that one
    /// old attempt, never for a live retry.
    fn check_dice_pad(
        &self,
        campaign: &str,
        attempt: u64,
        pad: Option<&[u8]>,
    ) -> Result<(), HostError> {
        let Some(pad) = pad else {
            return Ok(());
        };
        let fingerprint: [u8; 32] = Sha256::digest(pad).into();
        let mut seen = self
            .dice_pads
            .lock()
            .map_err(|_| HostError::Io("the dice guard lock is poisoned".to_owned()))?;
        let key = (campaign.to_owned(), attempt);
        if let Some(previous) = seen.get(&key) {
            if *previous != fingerprint {
                return Err(HostError::DiceEntropyReused);
            }
            return Ok(());
        }
        if seen.len() >= MAX_TRACKED_CAMPAIGNS * 64
            && let Some(oldest) = seen.keys().next().cloned()
        {
            seen.remove(&oldest);
        }
        seen.insert(key, fingerprint);
        Ok(())
    }

    /// Runs one invocation under the policy.
    ///
    /// Guest-side refusals (`Interrupt`, `MemoryLimit`, `StackLimit`, `OutputLimit`,
    /// `GuestException`) are a successful supervision. Broken policy, capacity, cancellation,
    /// the supervision deadline, a missing helper or a malformed report are [`HostError`]s.
    pub fn invoke(&self, request: InvokeRequest<'_>) -> Result<HostOutcome, HostError> {
        crate::platform_support()?;
        // Package sources are refused before any process work. The process boundary exists, but
        // OS rights (filesystem, network) do not yet (ADR-0068, EV-1.1b), so running a package
        // here would claim an isolation this build does not provide.
        if request.source.trust() == ExecutionTrust::UntrustedPackage {
            return Err(HostError::UntrustedSource(
                "the OS rights adapter is EV-1.1b",
            ));
        }
        if request.cancel.is_cancelled() {
            return Err(HostError::Cancelled);
        }
        self.check_dice_pad(request.campaign, request.attempt, request.sdk.dice_pad)?;
        let path = self.helper.path()?;
        if !path.is_file() {
            return Err(HostError::HelperUnavailable(format!(
                "{} is missing",
                path.display()
            )));
        }
        let path = path.as_path();
        // Capacity is released when the permit drops, including on every error path below.
        let _permit = self.admission.try_enter(request.campaign)?;
        self.restarts.check(request.campaign, Instant::now())?;
        let result = self.run(path, &request);
        if let Err(error) = &result
            && error.counts_as_helper_failure()
        {
            self.restarts
                .record_failure(request.campaign, Instant::now());
        }
        result
    }

    fn run(&self, path: &Path, request: &InvokeRequest<'_>) -> Result<HostOutcome, HostError> {
        let started = Instant::now();
        let invocation = InvocationId {
            attempt: request.attempt,
            generation: request.source.generation(),
            package_sha256: request.source.sha256().to_owned(),
            input_sha256: hash_hex(request.input.as_bytes()),
        };
        let namespace = PluginNamespace::new(&invocation.package_sha256, invocation.generation)
            .map_err(|_| {
                HostError::InvalidInput("the source identity is not a usable store namespace")
            })?;
        let snapshot = snapshot_of(request)?;
        let dice_pad = request.sdk.dice_pad.map(hex_bytes);
        let frame = RequestFrame {
            version: REQUEST_VERSION,
            profile: PROFILE_ID.to_owned(),
            invocation: invocation.clone(),
            budget: GuestBudget {
                guest_wall_ms: self.policy.guest_wall_ms,
                vm_bytes: self.policy.vm_bytes,
                stack_bytes: self.policy.stack_bytes,
                result_bytes: self.policy.result_bytes,
                effect_count: self.policy.effect_count,
                effect_bytes: self.policy.effect_bytes,
                cache_entries: self.policy.cache_entries,
                cache_ttl_ms: self.policy.cache_ttl_ms,
            },
            source: request.source.source().to_owned(),
            input: request.input.to_owned(),
            // The frame owns the snapshot it sends; the same rows are validated against the
            // reported batch below, so both sides are compared with what the guest actually got.
            snapshot: snapshot.clone(),
            dice_pad,
        };
        let encoded = serde_json::to_vec(&frame)
            .map_err(|error| HostError::Io(format!("request encoding failed: {error}")))?;
        if encoded.len() > self.policy.input_bytes {
            return Err(HostError::InputTooLarge(encoded.len()));
        }

        let mut child = ReapedChild(spawn(path)?);
        let stdin = child
            .0
            .stdin
            .take()
            .ok_or_else(|| HostError::Io("helper stdin is unavailable".to_owned()))?;
        // The request is written on its own thread: a helper that never reads would otherwise
        // block the caller inside `write_all`, before the deadline or cancellation could apply.
        let writer = frame_writer(stdin, encoded, self.policy.input_bytes);
        let stdout = child
            .0
            .stdout
            .take()
            .ok_or_else(|| HostError::Io("helper stdout is unavailable".to_owned()))?;
        let stderr = child
            .0
            .stderr
            .take()
            .ok_or_else(|| HostError::Io("helper stderr is unavailable".to_owned()))?;
        // Separate flags: stdout overflow means the helper broke its frame contract, while stderr
        // overflow only truncates the diagnostic and must not change the guest classification.
        let stdout_overflow = Arc::new(AtomicBool::new(false));
        let stderr_overflow = Arc::new(AtomicBool::new(false));
        // The reader also has to see the length prefix, so its cap is the frame budget plus the
        // prefix. The frame parser below enforces the payload budget itself.
        let stdout_reader = bounded_reader(
            stdout,
            self.policy
                .result_bytes
                .saturating_add(frame::LENGTH_PREFIX_BYTES),
            Arc::clone(&stdout_overflow),
        );
        let stderr_reader = bounded_reader(
            stderr,
            self.policy.stderr_bytes,
            Arc::clone(&stderr_overflow),
        );

        let deadline = started + Duration::from_millis(self.policy.parent_deadline_ms);
        let forced = loop {
            if request.cancel.is_cancelled() {
                child.kill();
                break Some(HostError::Cancelled);
            }
            if Instant::now() >= deadline {
                child.kill();
                break Some(HostError::Deadline);
            }
            // A helper that stops reading before taking a well-formed request is a helper failure;
            // reporting it here keeps the caller from waiting for a report that cannot come.
            // The writer sends exactly once, so a disconnect after that message means success.
            match writer.try_recv() {
                Ok(Ok(())) | Err(mpsc::TryRecvError::Empty) => {}
                Ok(Err(error)) => {
                    child.kill();
                    break Some(write_error(error));
                }
                // The sender is dropped only after its single `send`, which succeeded.
                Err(mpsc::TryRecvError::Disconnected) => {}
            }
            match child.0.try_wait() {
                Ok(Some(_)) => break None,
                Ok(None) => {}
                Err(error) => {
                    child.kill();
                    break Some(HostError::Io(error.to_string()));
                }
            }
            thread::sleep(POLL_INTERVAL);
        };
        let status = child
            .0
            .wait()
            .map_err(|error| HostError::Io(error.to_string()))?;
        // Cancellation and the supervision deadline outrank whatever the pipes still hold: the
        // result is not accepted, and the readers are detached instead of awaited.
        if let Some(error) = forced {
            return Err(error);
        }
        let stdout = await_reader(stdout_reader, "stdout")?;
        let stderr = await_reader(stderr_reader, "stderr")?;
        let wall_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let stderr = String::from_utf8_lossy(&stderr).into_owned();
        if stdout_overflow.load(Ordering::Relaxed) {
            // The helper wrote past its own frame budget: a helper failure, not a guest refusal.
            return Err(HostError::FrameTooLarge(stdout.len()));
        }
        if stdout.is_empty() {
            return Err(HostError::WorkerExit(status.to_string()));
        }
        let mut cursor = std::io::Cursor::new(&stdout);
        let payload = match frame::read_frame(&mut cursor, self.policy.result_bytes) {
            Ok(payload) => payload,
            Err(FrameError::TooLarge(_)) => return Err(HostError::FrameTooLarge(stdout.len())),
            Err(FrameError::Truncated) => {
                return Err(HostError::InvalidReport("the report frame is truncated"));
            }
            Err(FrameError::Io(message)) => return Err(HostError::Io(message)),
        };
        let report: GuestReport = serde_json::from_slice(&payload).map_err(|_| {
            HostError::InvalidReport("the report is not a valid JSON object with known fields")
        })?;
        if !report.matches(&invocation) {
            return Err(HostError::StaleResult);
        }
        // The helper reports what it observed about itself; refusing a mismatch keeps the
        // hardening claim testable instead of assumed (EV-1.1b). Absent facts mean the platform
        // gives no observation, and no probe is claimed there.
        if self.hardened_startup
            && let Some(facts) = &report.startup
            && !facts.is_hardened(&std::env::temp_dir())
        {
            return Err(HostError::Unsandboxed(
                "the helper inherited a descriptor, the environment or the parent's group",
            ));
        }
        // The helper's own engine failing is a helper failure, so it feeds the restart budget
        // instead of being returned to the caller as a successful guest result.
        if report.outcome.is_helper_failure() {
            return Err(HostError::InvalidReport(match report.outcome {
                GuestOutcome::HostError => "the guest engine failed inside the helper",
                _ => "the helper refused a request the host considers valid",
            }));
        }
        // A refused invocation has no effects: accepting a batch from an error path would turn a
        // partial result into a commit later.
        if report.outcome != GuestOutcome::Ok && !report.effects.is_empty() {
            return Err(HostError::InvalidEffects(
                "a refused invocation reported staged effects",
            ));
        }
        // The helper already validated the batch; the host validates it again with the same
        // functions against the rows it actually sent, so neither side alone is trusted.
        if let Err(problem) = validate_effects_budget(
            &report.effects,
            self.policy.effect_count,
            self.policy.effect_bytes,
        )
        .and_then(|()| validate_effects(&report.effects, &namespace, &snapshot.store))
        {
            return Err(HostError::InvalidEffects(problem.code()));
        }
        // Every reported draw is re-evaluated from the same pad with the same crate functions.
        // A guest can know the pad; it still cannot report a roll the host does not reproduce.
        if let Err(code) = verify_dice(
            &report.effects.dice_draws,
            request.sdk.dice_pad,
            self.policy.effect_count,
        ) {
            return Err(HostError::InvalidEffects(code));
        }
        Ok(HostOutcome {
            outcome: report.outcome,
            value: report.value,
            detail: report.detail,
            effects: report.effects,
            stderr,
            wall_ms,
        })
    }
}

/// Replays every reported draw from the pad and compares the complete roll.
///
/// An absent pad with reported draws is a refusal, not an empty check: the helper must never be
/// able to stage dice without entropy the host can verify.
fn verify_dice(
    draws: &[crate::sdk::DiceDraw],
    pad: Option<&[u8]>,
    draw_limit: usize,
) -> Result<(), &'static str> {
    if draws.is_empty() {
        return Ok(());
    }
    let Some(pad) = pad else {
        return Err("dice_mismatch");
    };
    if draws.len() > draw_limit {
        return Err("effects_limit");
    }
    let mut cursor = 0_usize;
    for draw in draws {
        if draw.offset != cursor {
            return Err("dice_mismatch");
        }
        let mut window = crate::sdk::dice::Pad::at(pad, cursor);
        crate::sdk::dice::verify_roll(&draw.expression, &mut window, &draw.roll)?;
        let consumed = window.cursor() - cursor;
        if consumed != draw.bytes {
            return Err("dice_mismatch");
        }
        cursor = window.cursor();
    }
    Ok(())
}

fn hex_bytes(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut out, byte| {
            use std::fmt::Write as _;
            let _ = write!(out, "{byte:02x}");
            out
        })
}

/// Builds the immutable snapshot, refusing anything the helper would have to guess at.
fn snapshot_of(request: &InvokeRequest<'_>) -> Result<SdkSnapshot, HostError> {
    let view = request.sdk.view.unwrap_or("{}");
    let parsed: Value =
        serde_json::from_str(view).map_err(|_| HostError::InvalidInput("the view is not JSON"))?;
    if !parsed.is_object() {
        return Err(HostError::InvalidInput("the view must be a JSON object"));
    }
    let store = request.sdk.store.cloned().unwrap_or_default();
    for key in store.keys() {
        store::validate_key(key)
            .map_err(|_| HostError::InvalidInput("a committed store key is not valid"))?;
    }
    Ok(SdkSnapshot {
        view: view.to_owned(),
        store,
    })
}

fn spawn(path: &Path) -> Result<Child, HostError> {
    let mut command = Command::new(path);
    command
        .env_clear()
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Give the helper its own group so a signal aimed at the host's group does not reach it.
        command.process_group(0);
    }
    command
        .spawn()
        .map_err(|error| HostError::HelperUnavailable(format!("{}: {error}", path.display())))
}

fn write_error(error: FrameError) -> HostError {
    match error {
        FrameError::TooLarge(bytes) => HostError::FrameTooLarge(bytes),
        FrameError::Truncated => HostError::InvalidReport("the request frame was truncated"),
        FrameError::Io(message) => {
            // The helper stopped reading before consuming a well-formed request; that is the same
            // class of failure as stopping without a report.
            HostError::WorkerExit(format!("the helper stopped reading its input: {message}"))
        }
    }
}

/// Writes the request frame on a detached thread and reports the outcome over a channel.
fn frame_writer(
    mut stdin: std::process::ChildStdin,
    encoded: Vec<u8>,
    max_bytes: usize,
) -> Receiver<Result<(), FrameError>> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let result = frame::write_frame(&mut stdin, &encoded, max_bytes);
        let _ = sender.send(result);
    });
    receiver
}

/// Waits for one reader with the bounded grace period instead of joining unconditionally.
fn await_reader(
    reader: Receiver<std::io::Result<Vec<u8>>>,
    which: &'static str,
) -> Result<Vec<u8>, HostError> {
    match reader.recv_timeout(READER_GRACE) {
        Ok(Ok(bytes)) => Ok(bytes),
        Ok(Err(error)) => Err(HostError::Io(format!("{which}: {error}"))),
        Err(mpsc::RecvTimeoutError::Timeout) => Err(HostError::InvalidReport(
            "the helper left an output pipe open after exiting",
        )),
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            Err(HostError::Io(format!("the {which} reader vanished")))
        }
    }
}

/// Reads a pipe while retaining at most `limit` bytes and keeps draining afterwards so the child
/// never blocks on a full pipe.
fn bounded_reader<R: Read + Send + 'static>(
    mut pipe: R,
    limit: usize,
    overflow: Arc<AtomicBool>,
) -> Receiver<std::io::Result<Vec<u8>>> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let result = (|| {
            let mut kept = Vec::new();
            let mut buffer = [0_u8; 4096];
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
            }
        })();
        // The caller may have given up already; a closed receiver is not an error.
        let _ = sender.send(result);
    });
    receiver
}

/// Kills and reaps the helper even when setup, polling or validation fails.
struct ReapedChild(Child);

impl ReapedChild {
    fn kill(&mut self) {
        let _ = self.0.kill();
    }
}

impl Drop for ReapedChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
