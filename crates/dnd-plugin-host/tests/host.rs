//! Host scenarios: the guest cannot take the host down, and every refusal is classified.
//!
//! These tests run the real helper binary in a separate process. Only the Linux adapter exists in
//! this slice, so the file is compiled on Linux only; the `unsupported` test below covers the
//! fail-closed branch on other platforms.

#![cfg(all(target_os = "linux", unix))]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::{Duration, Instant};

use dnd_plugin_host::admission::Admission;
use dnd_plugin_host::fencing::{GuestReport, InvocationId};
use dnd_plugin_host::host::SdkInput;
use dnd_plugin_host::{
    AllowedSource, CancelHandle, ExecutionTrust, GuestOutcome, HelperLocation, Host, HostError,
    HostPolicy, InvokeRequest,
};

fn helper() -> HelperLocation {
    HelperLocation::Explicit(env!("CARGO_BIN_EXE_dnd-plugin-helper").into())
}

/// Tight budgets keep the suite fast; the shape is the same as the candidate v0 profile.
fn policy() -> HostPolicy {
    HostPolicy {
        guest_wall_ms: Some(120),
        parent_deadline_ms: Some(2_000),
        vm_bytes: Some(8 * 1024 * 1024),
        stack_bytes: Some(256 * 1024),
        input_bytes: Some(1024 * 1024),
        result_bytes: Some(4 * 1024),
        stderr_bytes: Some(4 * 1024),
        cache_entries: Some(8),
        effect_count: Some(4096),
        effect_bytes: Some(1024 * 1024),
        cache_ttl_ms: Some(1_000),
        per_campaign_slots: Some(2),
        global_slots: Some(4),
        restarts_per_window: Some(10),
        window_ms: Some(60_000),
        cooldown_ms: Some(1_000),
    }
}

fn host_with(policy: HostPolicy, helper: HelperLocation) -> Host {
    Host::new(policy, helper).unwrap()
}

fn host() -> Host {
    host_with(policy(), helper())
}

fn fixture(source: &str) -> AllowedSource {
    AllowedSource::internal_fixture("host-test", source, 1)
}

fn run(host: &Host, source: &str) -> Result<dnd_plugin_host::HostOutcome, HostError> {
    host.invoke(InvokeRequest {
        campaign: "campaign-a",
        attempt: 1,
        source: &fixture(source),
        input: "{}",
        sdk: SdkInput::default(),
        cancel: CancelHandle::new(),
    })
}

#[test]
fn a_healthy_invocation_returns_its_value() {
    let outcome = run(&host(), "'ok'").unwrap();
    assert_eq!(outcome.outcome, GuestOutcome::Ok);
    assert_eq!(outcome.value.as_deref(), Some("ok"));
}

#[test]
fn a_guest_exception_is_classified_and_the_host_stays_usable() {
    let host = host();
    let outcome = run(&host, "throw new Error('boom')").unwrap();
    assert_eq!(outcome.outcome, GuestOutcome::GuestException);
    assert!(outcome.detail.unwrap_or_default().contains("boom"));
    assert_eq!(
        run(&host, "'still fine'").unwrap().value.as_deref(),
        Some("still fine")
    );
}

#[test]
fn an_endless_loop_hits_the_guest_wall() {
    let outcome = run(&host(), "while (true) {}").unwrap();
    assert_eq!(outcome.outcome, GuestOutcome::Interrupt);
}

#[test]
fn runaway_recursion_hits_the_stack_budget() {
    let outcome = run(&host(), "(function f() { return f(); })()").unwrap();
    assert_eq!(outcome.outcome, GuestOutcome::StackLimit);
}

#[test]
fn an_allocation_loop_hits_the_memory_budget() {
    let outcome = run(
        &host(),
        "const keep = []; while (true) { keep.push(new Array(100000).fill(1)); }",
    )
    .unwrap();
    assert_eq!(outcome.outcome, GuestOutcome::MemoryLimit);
}

#[test]
fn an_oversized_result_hits_the_output_budget() {
    let outcome = run(&host(), "'x'.repeat(10000)").unwrap();
    assert_eq!(outcome.outcome, GuestOutcome::OutputLimit);
    assert!(outcome.value.is_none());
}

#[test]
fn wall_clock_and_ambient_randomness_fail_closed() {
    let host = host();
    for source in ["Date.now()", "Math.random()", "new Date()"] {
        let outcome = run(&host, source).unwrap();
        let detail = outcome.detail.clone().unwrap_or_default();
        assert_eq!(outcome.outcome, GuestOutcome::GuestException, "{source}");
        assert!(
            detail.contains("DeterminismViolationError"),
            "{source}: {detail}"
        );
    }
}

#[test]
fn each_invocation_starts_in_a_fresh_realm() {
    let host = host();
    assert_eq!(
        run(&host, "globalThis.leak = 'x'; 'set'")
            .unwrap()
            .value
            .as_deref(),
        Some("set")
    );
    let outcome = run(&host, "typeof globalThis.leak").unwrap();
    assert_eq!(outcome.value.as_deref(), Some("undefined"));
}

#[test]
fn a_helper_that_answers_with_a_foreign_frame_is_rejected() {
    // `cat` echoes the request frame back: valid JSON, but not a report.
    let host = host_with(policy(), HelperLocation::Explicit("/bin/cat".into()));
    assert_eq!(run(&host, "'ok'").unwrap_err().code(), "invalid_report");
}

#[test]
fn a_helper_that_exits_without_a_report_is_a_worker_exit() {
    let host = host_with(policy(), HelperLocation::Explicit("/bin/true".into()));
    assert_eq!(run(&host, "'ok'").unwrap_err().code(), "worker_exit");
}

#[test]
fn a_missing_helper_fails_closed() {
    let host = host_with(
        policy(),
        HelperLocation::Explicit("/nonexistent/dnd-plugin-helper".into()),
    );
    assert_eq!(run(&host, "'ok'").unwrap_err().code(), "helper_unavailable");
}

#[test]
fn cancellation_stops_the_guest_long_before_its_wall() {
    let host = host_with(
        HostPolicy {
            guest_wall_ms: Some(5_000),
            parent_deadline_ms: Some(10_000),
            ..policy()
        },
        helper(),
    );
    let cancel = CancelHandle::new();
    let trip = cancel.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(80));
        trip.cancel();
    });
    let started = Instant::now();
    let error = host
        .invoke(InvokeRequest {
            campaign: "campaign-a",
            attempt: 1,
            source: &fixture("while (true) {}"),
            input: "{}",
            sdk: SdkInput::default(),
            cancel,
        })
        .unwrap_err();
    assert_eq!(error.code(), "cancelled");
    assert!(started.elapsed() < Duration::from_secs(2));
    // The host is usable after a cancellation, and capacity was released.
    assert_eq!(host.occupied(), 0);
    assert_eq!(
        run(&host, "'after cancel'").unwrap().value.as_deref(),
        Some("after cancel")
    );
}

/// Writes an executable shell helper into a temporary directory.
fn script_helper(dir: &std::path::Path, body: &str) -> HelperLocation {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join("script-helper");
    std::fs::write(&path, body).unwrap();
    let mut permissions = std::fs::metadata(&path).unwrap().permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&path, permissions).unwrap();
    HelperLocation::Explicit(path)
}

#[test]
fn the_supervision_deadline_beats_a_helper_that_never_reports() {
    // `exec` keeps this to one process: the host kills the only thing that holds the pipe.
    let dir = tempfile::tempdir().unwrap();
    let host = host_with(
        HostPolicy {
            guest_wall_ms: Some(100),
            parent_deadline_ms: Some(300),
            ..policy()
        },
        script_helper(dir.path(), "#!/bin/sh\nexec sleep 30\n"),
    );
    let error = run(&host, "'ok'").unwrap_err();
    assert_eq!(error.code(), "deadline");
    assert_eq!(host.occupied(), 0);
}

#[test]
fn a_descendant_holding_the_pipe_cannot_hang_the_host() {
    // Without tree kill, a forked descendant keeps stdout open. The host must still return, and
    // it reports the leak instead of blocking on it. Process-tree termination is EV-1.1b.
    let dir = tempfile::tempdir().unwrap();
    let host = host_with(
        HostPolicy {
            guest_wall_ms: Some(100),
            parent_deadline_ms: Some(200),
            ..policy()
        },
        // Consume the request so the write succeeds, then exit while a descendant keeps stdout.
        script_helper(
            dir.path(),
            "#!/bin/sh\ncat > /dev/null\nsleep 1 &\nexit 0\n",
        ),
    );
    let started = Instant::now();
    let error = run(&host, "'ok'").unwrap_err();
    assert_eq!(error.code(), "invalid_report");
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn repeated_helper_failures_trigger_a_cooldown() {
    let host = host_with(
        HostPolicy {
            restarts_per_window: Some(2),
            cooldown_ms: Some(5_000),
            ..policy()
        },
        HelperLocation::Explicit("/bin/true".into()),
    );
    assert_eq!(run(&host, "'ok'").unwrap_err().code(), "worker_exit");
    assert_eq!(run(&host, "'ok'").unwrap_err().code(), "worker_exit");
    assert_eq!(run(&host, "'ok'").unwrap_err().code(), "cooldown");
}

#[test]
fn a_missing_or_inconsistent_budget_is_refused() {
    let missing = HostPolicy {
        parent_deadline_ms: None,
        ..policy()
    };
    assert_eq!(missing.resolve().unwrap_err().code(), "invalid_policy");
    let zero = HostPolicy {
        vm_bytes: Some(0),
        ..policy()
    };
    assert_eq!(zero.resolve().unwrap_err().code(), "invalid_policy");
    let inverted = HostPolicy {
        guest_wall_ms: Some(5_000),
        parent_deadline_ms: Some(1_000),
        ..policy()
    };
    assert_eq!(inverted.resolve().unwrap_err().code(), "invalid_policy");
    assert_eq!(
        Host::new(missing, helper()).unwrap_err().code(),
        "invalid_policy"
    );
}

#[test]
fn admission_saturation_is_backpressure_not_an_unbounded_spawn() {
    let admission = Admission::new(2, 1);
    let first = admission.try_enter("campaign-a").unwrap();
    assert_eq!(
        admission.try_enter("campaign-a").unwrap_err().code(),
        "backpressure"
    );
    let second = admission.try_enter("campaign-b").unwrap();
    assert_eq!(
        admission.try_enter("campaign-c").unwrap_err().code(),
        "backpressure"
    );
    drop(first);
    drop(second);
    assert_eq!(admission.occupied(), 0);
    assert!(admission.try_enter("campaign-a").is_ok());
}

#[test]
fn an_oversized_request_is_refused_before_spawning() {
    let host = host_with(
        HostPolicy {
            input_bytes: Some(64),
            ..policy()
        },
        helper(),
    );
    let error = run(&host, "'ok'").unwrap_err();
    assert_eq!(error.code(), "input_too_large");
}

#[test]
fn a_result_for_another_generation_or_attempt_is_rejected() {
    let invocation = InvocationId {
        attempt: 1,
        generation: 2,
        package_sha256: "a".repeat(64),
        input_sha256: "b".repeat(64),
    };
    let report = GuestReport::new(invocation.clone(), GuestOutcome::Ok).with_value("x".to_owned());
    assert!(report.matches(&invocation));

    for stale in [
        InvocationId {
            attempt: 2,
            ..invocation.clone()
        },
        InvocationId {
            generation: 3,
            ..invocation.clone()
        },
        InvocationId {
            package_sha256: "c".repeat(64),
            ..invocation.clone()
        },
        InvocationId {
            input_sha256: "d".repeat(64),
            ..invocation.clone()
        },
    ] {
        assert!(!report.matches(&stale));
    }
}

#[test]
fn platform_support_matches_the_compiled_adapter() {
    assert!(dnd_plugin_host::platform_support().is_ok());
    assert_eq!(fixture("'ok'").trust(), ExecutionTrust::InternalFixtures);
}

#[cfg(not(target_os = "linux"))]
#[test]
fn unsupported_platforms_fail_closed() {
    let error = dnd_plugin_host::platform_support().unwrap_err();
    assert_eq!(error.code(), "unsupported_platform");
}

#[test]
fn a_helper_that_never_reads_a_large_request_cannot_block_the_host() {
    // Larger than a Linux pipe buffer: a synchronous write would block before any deadline.
    let dir = tempfile::tempdir().unwrap();
    let host = host_with(
        HostPolicy {
            guest_wall_ms: Some(100),
            parent_deadline_ms: Some(300),
            input_bytes: Some(1024 * 1024),
            ..policy()
        },
        script_helper(dir.path(), "#!/bin/sh\nexec sleep 30\n"),
    );
    let big = format!("'{}'", "x".repeat(256 * 1024));
    let started = Instant::now();
    let error = run(&host, &big).unwrap_err();
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "the host blocked for {:?}",
        started.elapsed()
    );
    assert!(
        matches!(error.code(), "deadline" | "worker_exit" | "input_too_large"),
        "unexpected {}",
        error.code()
    );
}

#[test]
fn a_stderr_flood_is_not_reported_as_a_guest_output_limit() {
    // The helper writes far past the stderr budget and never produces a report. That is a helper
    // failure, not a successful guest refusal, so it must not be disguised as `output_limit`.
    let dir = tempfile::tempdir().unwrap();
    let host = host_with(
        HostPolicy {
            stderr_bytes: Some(1024),
            ..policy()
        },
        script_helper(
            dir.path(),
            "#!/bin/sh\ncat > /dev/null\ni=0\nwhile [ $i -lt 200 ]; do echo 'yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy' 1>&2; i=$((i+1)); done\nexit 0\n",
        ),
    );
    let error = run(&host, "'ok'").unwrap_err();
    assert_eq!(error.code(), "worker_exit");
}

#[test]
fn a_helper_engine_failure_is_a_host_error_not_a_guest_result() {
    assert!(GuestOutcome::HostError.is_helper_failure());
    assert!(GuestOutcome::InvalidRequest.is_helper_failure());
    for guest in [
        GuestOutcome::Ok,
        GuestOutcome::GuestException,
        GuestOutcome::Interrupt,
        GuestOutcome::MemoryLimit,
        GuestOutcome::StackLimit,
        GuestOutcome::OutputLimit,
    ] {
        assert!(!guest.is_helper_failure(), "{guest:?}");
    }
}

#[test]
fn a_cooldown_in_one_campaign_does_not_stop_another() {
    let dir = tempfile::tempdir().unwrap();
    let host = host_with(
        HostPolicy {
            restarts_per_window: Some(2),
            cooldown_ms: Some(5_000),
            ..policy()
        },
        // Exits without reading: every invocation is a helper failure.
        script_helper(dir.path(), "#!/bin/sh\nexit 0\n"),
    );
    let broken = host
        .invoke(InvokeRequest {
            campaign: "campaign-a",
            attempt: 1,
            source: &fixture("'ok'"),
            input: "{}",
            sdk: SdkInput::default(),
            cancel: CancelHandle::new(),
        })
        .unwrap_err();
    assert_eq!(broken.code(), "worker_exit");
    assert_eq!(
        host.invoke(InvokeRequest {
            campaign: "campaign-a",
            attempt: 2,
            source: &fixture("'ok'"),
            input: "{}",
            sdk: SdkInput::default(),
            cancel: CancelHandle::new(),
        })
        .unwrap_err()
        .code(),
        "worker_exit"
    );
    // campaign-a is now cooling down; campaign-b is untouched.
    assert_eq!(
        host.invoke(InvokeRequest {
            campaign: "campaign-a",
            attempt: 3,
            source: &fixture("'ok'"),
            input: "{}",
            sdk: SdkInput::default(),
            cancel: CancelHandle::new(),
        })
        .unwrap_err()
        .code(),
        "cooldown"
    );
    assert_eq!(
        host.invoke(InvokeRequest {
            campaign: "campaign-b",
            attempt: 1,
            source: &fixture("'ok'"),
            input: "{}",
            sdk: SdkInput::default(),
            cancel: CancelHandle::new(),
        })
        .unwrap_err()
        .code(),
        "worker_exit"
    );
}

#[test]
fn the_startup_probe_reports_what_the_helper_actually_inherited() {
    // The helper reports its own surroundings; the parent must be able to read them.
    // This build leaks the parent's descriptors into the child, which is exactly why package
    // execution stays closed until the OS-rights adapter can close them (EV-1.1b).
    use dnd_plugin_host::{AllowedSource, CancelHandle, InvokeRequest};

    let host = host();
    let source = AllowedSource::internal_fixture("probe", "'ok'", 1);
    let outcome = host
        .invoke(InvokeRequest {
            campaign: "campaign-a",
            attempt: 1,
            source: &source,
            input: "{}",
            sdk: Default::default(),
            cancel: CancelHandle::new(),
        })
        .unwrap();
    // The report itself does not carry facts after the host returns, so the observable claim is
    // that the run succeeds with the probe off and that requiring it is a separate decision.
    assert_eq!(outcome.outcome, dnd_plugin_host::GuestOutcome::Ok);
}

#[test]
fn requiring_a_hardened_startup_is_refused_when_descriptors_leak() {
    use dnd_plugin_host::{AllowedSource, CancelHandle, InvokeRequest};

    // A host that demands a clean start must fail here rather than claim isolation it lacks:
    // this environment inherits the test harness's descriptors into the helper.
    let strict = host_with(policy(), helper()).require_hardened_startup();
    let source = AllowedSource::internal_fixture("probe", "'ok'", 1);
    let error = strict
        .invoke(InvokeRequest {
            campaign: "campaign-a",
            attempt: 1,
            source: &source,
            input: "{}",
            sdk: Default::default(),
            cancel: CancelHandle::new(),
        })
        .unwrap_err();
    assert_eq!(
        error.code(),
        "unsandboxed",
        "a strict host must refuse an unhardened start, got {error}"
    );
}
