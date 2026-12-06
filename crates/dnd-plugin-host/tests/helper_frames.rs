//! Direct helper admission and atomic output framing through its public binary protocol.
#![cfg(all(target_os = "linux", unix))]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use dnd_plugin_host::GuestOutcome;
use dnd_plugin_host::fencing::{GuestReport, InvocationId, REQUEST_VERSION};
use dnd_plugin_host::frame::{GuestBudget, RequestFrame, SdkSnapshot, read_frame, write_frame};
use dnd_plugin_host::profile::PROFILE_ID;
use std::io::Cursor;
use std::process::{Command, Output, Stdio};

fn request(source: &str) -> RequestFrame {
    RequestFrame {
        version: REQUEST_VERSION,
        profile: PROFILE_ID.to_owned(),
        invocation: InvocationId {
            attempt: 1,
            generation: 1,
            package_sha256: "a".repeat(64),
            input_sha256: "b".repeat(64),
        },
        budget: GuestBudget {
            guest_wall_ms: 200,
            vm_bytes: 8 * 1024 * 1024,
            stack_bytes: 256 * 1024,
            result_bytes: 4096,
            effect_count: 4096,
            effect_bytes: 1024 * 1024,
            cache_entries: 8,
            cache_ttl_ms: 1000,
        },
        source: source.to_owned(),
        input: "{}".to_owned(),
        snapshot: SdkSnapshot {
            view: "{}".to_owned(),
            store: Default::default(),
        },
        dice_pad: None,
    }
}

fn raw(bytes: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_dnd-plugin-helper"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    write_frame(&mut stdin, bytes, 16 * 1024 * 1024).unwrap();
    drop(stdin);
    child.wait_with_output().unwrap()
}

fn report(request: &RequestFrame) -> GuestReport {
    let output = raw(&serde_json::to_vec(request).unwrap());
    assert!(output.status.success(), "{:?}", output);
    let mut cursor = Cursor::new(output.stdout.as_slice());
    let bytes = read_frame(&mut cursor, request.budget.result_bytes).unwrap();
    assert_eq!(
        cursor.position() as usize,
        output.stdout.len(),
        "exactly one complete frame"
    );
    serde_json::from_slice(&bytes).unwrap()
}

#[test]
fn wrong_request_versions_and_zero_budgets_refuse_before_guest_execution() {
    for version in [0, 2, REQUEST_VERSION + 1] {
        let mut r = request("ctx.store.set('should-not-run',1);while(true){}");
        r.version = version;
        let report = report(&r);
        assert_eq!(report.outcome, GuestOutcome::InvalidRequest);
        assert!(report.effects.is_empty());
    }
    for count_zero in [true, false] {
        let mut r = request("while(true){}");
        if count_zero {
            r.budget.effect_count = 0;
        } else {
            r.budget.effect_bytes = 0;
        }
        assert_eq!(report(&r).outcome, GuestOutcome::InvalidRequest);
    }
}

#[test]
fn missing_new_budget_fields_fail_closed_without_any_partial_stdout() {
    for field in ["effect_count", "effect_bytes"] {
        let mut r = serde_json::to_value(request("while(true){}")).unwrap();
        r["budget"].as_object_mut().unwrap().remove(field);
        let output = raw(&serde_json::to_vec(&r).unwrap());
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn escaped_report_overflow_produces_one_complete_empty_output_limit_frame() {
    let mut r = request("ctx.store.set('before',1); '\"'.repeat(1000)");
    r.budget.result_bytes = 1500;
    let report = report(&r);
    assert_eq!(report.outcome, GuestOutcome::OutputLimit);
    assert!(report.effects.is_empty());
    assert!(report.value.is_none());
}

#[test]
fn a_budget_too_small_for_even_the_fallback_emits_no_partial_frame() {
    let mut r = request("'ok'");
    r.budget.result_bytes = 1;
    let output = raw(&serde_json::to_vec(&r).unwrap());
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
}
