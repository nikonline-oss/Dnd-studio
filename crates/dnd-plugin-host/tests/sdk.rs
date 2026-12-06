//! EV-1.2: the Prelude SDK v0 contract, exercised through the real helper process.
//!
//! Each test asserts one property a reviewer can check against ADR-0067: what a guest may read,
//! what it may stage, that a single refusal discards the whole batch, that the bridge is gone
//! before guest source runs, and that the host accepts a batch only after validating it again.
//!
//! These tests run the helper binary, so the file is Linux-only for the same reason as `host.rs`.

#![cfg(all(target_os = "linux", unix))]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;

use dnd_plugin_host::host::SdkInput;
use dnd_plugin_host::{
    AllowedSource, CancelHandle, GuestOutcome, HelperLocation, Host, HostError, HostOutcome,
    HostPolicy, InvokeRequest,
};
use serde_json::{Value, json};

#[path = "sdk/regressions.rs"]
mod regressions;

#[path = "sdk/limits.rs"]
mod limits;

#[path = "sdk/cache.rs"]
mod cache;

fn helper() -> HelperLocation {
    HelperLocation::Explicit(env!("CARGO_BIN_EXE_dnd-plugin-helper").into())
}

fn policy() -> HostPolicy {
    HostPolicy {
        guest_wall_ms: Some(200),
        parent_deadline_ms: Some(2_000),
        vm_bytes: Some(8 * 1024 * 1024),
        stack_bytes: Some(256 * 1024),
        input_bytes: Some(1024 * 1024),
        result_bytes: Some(64 * 1024),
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

fn host() -> Host {
    Host::new(policy(), helper()).unwrap()
}

fn invoke(
    host: &Host,
    source: &AllowedSource,
    view: &str,
    store: &BTreeMap<String, Value>,
) -> Result<HostOutcome, HostError> {
    host.invoke(InvokeRequest {
        campaign: "campaign-sdk",
        attempt: 1,
        source,
        input: "{}",
        sdk: SdkInput {
            view: Some(view),
            store: Some(store),
            dice_pad: None,
        },
        cancel: CancelHandle::new(),
    })
}

fn run(host: &Host, source: &str) -> HostOutcome {
    invoke(
        host,
        &AllowedSource::internal_fixture("sdk-test", source, 1),
        "{}",
        &BTreeMap::new(),
    )
    .unwrap()
}

fn value(outcome: &HostOutcome) -> String {
    outcome.value.clone().unwrap_or_default()
}

#[test]
fn a_guest_stages_store_changes_and_nothing_is_committed() {
    let host = host();
    let outcome = run(
        &host,
        r#"
        ctx.store.set('notes.count', 2);
        const seen = ctx.store.get('notes.count');
        ctx.store.set('notes.label', seen === 2 ? 'ok' : 'bad');
        'staged'
        "#,
    );
    assert_eq!(outcome.outcome, GuestOutcome::Ok);
    assert_eq!(value(&outcome), "staged");
    let keys: Vec<&str> = outcome
        .effects
        .store_changes
        .iter()
        .map(|change| change.key.as_str())
        .collect();
    assert_eq!(keys, ["notes.count", "notes.label"]);
    assert_eq!(outcome.effects.store_changes[0].value, Some(json!(2)));

    // The next invocation is a fresh realm with the same (still empty) committed rows.
    let again = run(&host, "typeof ctx.store.get('notes.count')");
    assert_eq!(value(&again), "undefined");
    assert!(again.effects.is_empty());
}

#[test]
fn committed_rows_of_the_namespace_are_readable_and_others_are_not() {
    let host = host();
    let mut store = BTreeMap::new();
    store.insert("notes.count".to_owned(), json!(7));
    let source = AllowedSource::internal_fixture(
        "sdk-test",
        "JSON.stringify([ctx.store.get('notes.count'), ctx.store.get('missing')])",
        1,
    );
    let outcome = invoke(&host, &source, "{}", &store).unwrap();
    assert_eq!(outcome.outcome, GuestOutcome::Ok);
    assert_eq!(value(&outcome), "[7,null]");
    assert!(outcome.effects.is_empty());
}

#[test]
fn a_refused_operation_discards_the_whole_batch_even_when_caught() {
    let host = host();
    let outcome = run(
        &host,
        r#"
        ctx.store.set('kept', 1);
        try { ctx.store.set('Bad Key', 2); } catch (error) { }
        'caught'
        "#,
    );
    assert_eq!(outcome.outcome, GuestOutcome::SdkError);
    assert_eq!(outcome.detail.as_deref(), Some("key_invalid"));
    assert!(outcome.value.is_none());
    assert!(outcome.effects.is_empty());
}

#[test]
fn an_oversized_value_is_refused_by_the_store_rules() {
    let host = host();
    let outcome = run(&host, "ctx.store.set('big', 'x'.repeat(70000)); 'done'");
    assert_eq!(outcome.outcome, GuestOutcome::SdkError);
    assert_eq!(outcome.detail.as_deref(), Some("value_too_large"));
    assert!(outcome.effects.is_empty());
}

#[test]
fn a_cache_hint_obeys_the_same_value_rules_as_the_store() {
    let host = host();
    let outcome = run(&host, "ctx.cache.set('hint', 'x'.repeat(70000)); 'done'");
    assert_eq!(outcome.outcome, GuestOutcome::SdkError);
    assert_eq!(outcome.detail.as_deref(), Some("value_too_large"));
    assert!(outcome.effects.is_empty());
}

#[test]
fn dice_and_rng_refuse_instead_of_inventing_a_roll() {
    let host = host();
    for source in ["ctx.dice.roll('1d20')", "ctx.rng.next()"] {
        let outcome = run(&host, source);
        assert_eq!(outcome.outcome, GuestOutcome::SdkError, "{source}");
        assert_eq!(
            outcome.detail.as_deref(),
            Some("rng_unavailable"),
            "{source}"
        );
        assert!(outcome.effects.is_empty());
    }
}

#[test]
fn a_journal_record_is_a_namespaced_request_not_an_envelope() {
    let host = host();
    let source = AllowedSource::internal_fixture(
        "sdk-test",
        r#"ctx.journal.record('trap.triggered', { seq: 1, actorId: 'spoofed' }); 'ok'"#,
        1,
    );
    let outcome = invoke(&host, &source, "{}", &BTreeMap::new()).unwrap();
    assert_eq!(outcome.outcome, GuestOutcome::Ok);
    let record = &outcome.effects.journal_records[0];
    assert_eq!(record.kind, "trap.triggered");
    // The namespace is stamped by the host side from the invocation, not taken from the guest.
    assert_eq!(record.namespace, source.sha256());
    // The payload keeps guest fields, but the record has no envelope fields to forge.
    let encoded = serde_json::to_value(record).unwrap();
    let mut names: Vec<&str> = encoded
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["namespace", "payload", "type"]);
    assert_eq!(record.payload["seq"], 1);
}

#[test]
fn a_bad_journal_label_or_payload_poisons_the_batch() {
    let host = host();
    let outcome = run(&host, "ctx.journal.record('Core.TurnEnd', {}); 'done'");
    assert_eq!(outcome.outcome, GuestOutcome::SdkError);
    assert_eq!(outcome.detail.as_deref(), Some("journal_type_invalid"));

    let oversized = run(
        &host,
        "ctx.journal.record('trap.triggered', { text: 'x'.repeat(17000) }); 'done'",
    );
    assert_eq!(oversized.outcome, GuestOutcome::SdkError);
    assert_eq!(oversized.detail.as_deref(), Some("journal_payload_invalid"));
    assert!(oversized.effects.is_empty());
}

#[test]
fn the_view_is_frozen_and_contains_only_the_snapshot() {
    let host = host();
    let source = AllowedSource::internal_fixture(
        "sdk-test",
        r#"
        'use strict';
        const before = ctx.view.pc.hp;
        let refused = false;
        try { ctx.view.pc.hp = 99; } catch (error) { refused = true; }
        JSON.stringify({
            before,
            refused,
            after: ctx.view.pc.hp,
            hidden: typeof ctx.view.gm,
        })
        "#,
        1,
    );
    let outcome = invoke(&host, &source, r#"{"pc":{"hp":5}}"#, &BTreeMap::new()).unwrap();
    assert_eq!(outcome.outcome, GuestOutcome::Ok);
    let answer: Value = serde_json::from_str(&value(&outcome)).unwrap();
    assert_eq!(answer["before"], 5);
    assert_eq!(answer["refused"], true);
    assert_eq!(answer["after"], 5);
    assert_eq!(answer["hidden"], "undefined");
}

#[test]
fn the_bridge_is_unreachable_from_guest_source() {
    let host = host();
    let outcome = run(
        &host,
        r#"
        JSON.stringify({
            sdk: typeof globalThis.__sdk,
            bootstrap: typeof globalThis.__sdk_bootstrap,
            ctxWritable: Object.getOwnPropertyDescriptor(globalThis, 'ctx').writable,
            identity: ctx.plugin.sdkVersion,
        })
        "#,
    );
    assert_eq!(outcome.outcome, GuestOutcome::Ok);
    let answer: Value = serde_json::from_str(&value(&outcome)).unwrap();
    assert_eq!(answer["sdk"], "undefined");
    assert_eq!(answer["bootstrap"], "undefined");
    assert_eq!(answer["ctxWritable"], false);
    assert_eq!(answer["identity"], 1, "SDK_VERSION 1 adds ctx.dice.roll");
}

#[test]
fn the_same_bundle_produces_the_same_batch() {
    let host = host();
    let source = r#"
        ctx.store.set('b', { two: 2 });
        ctx.store.set('a', [1, 2, 3]);
        ctx.store.delete('c');
        ctx.journal.record('trap.triggered', { dc: 13 });
        ctx.cache.set('hint', 'derived');
        'same'
    "#;
    let first = run(&host, source);
    let second = run(&host, source);
    assert_eq!(first.outcome, GuestOutcome::Ok);
    assert_eq!(
        serde_json::to_string(&first.effects).unwrap(),
        serde_json::to_string(&second.effects).unwrap()
    );
    assert_eq!(first.effects.store_changes.len(), 3);
}

#[test]
fn cache_writes_are_derived_and_reported_separately() {
    let host = host();
    let outcome = run(
        &host,
        r#"
        ctx.cache.set('hint', { value: 4 });
        ctx.store.set('authoritative', 4);
        String(ctx.cache.get('hint').value)
        "#,
    );
    assert_eq!(outcome.outcome, GuestOutcome::Ok);
    assert_eq!(value(&outcome), "4");
    assert_eq!(outcome.effects.store_changes.len(), 1);
    assert_eq!(outcome.effects.cache_writes.len(), 1);
    assert_eq!(outcome.effects.cache_writes[0].key, "hint");
}

#[test]
fn a_budget_refusal_is_not_reported_as_an_sdk_error() {
    let host = host();
    let outcome = run(
        &host,
        "try { ctx.store.set('Bad Key', 1); } catch (error) { } while (true) { }",
    );
    assert_eq!(outcome.outcome, GuestOutcome::Interrupt);
    assert!(outcome.effects.is_empty());
}

#[test]
fn a_batch_larger_than_the_report_budget_is_refused_not_truncated() {
    let host = host();
    let outcome = run(
        &host,
        "const blob = 'x'.repeat(40000); ctx.store.set('a', blob); ctx.store.set('b', blob); 'ok'",
    );
    // The report frame holds the value and the whole batch, so an oversized batch is a refusal
    // with no effects rather than a silently shortened commit.
    assert_eq!(outcome.outcome, GuestOutcome::OutputLimit);
    assert!(outcome.effects.is_empty());
}

#[test]
fn a_snapshot_the_host_cannot_frame_is_refused_before_spawning() {
    let host = host();
    let source = AllowedSource::internal_fixture("sdk-test", "'never runs'", 1);
    let mut store = BTreeMap::new();
    let array_view = invoke(&host, &source, "[]", &store).unwrap_err();
    assert_eq!(array_view.code(), "invalid_input");

    let not_json = invoke(&host, &source, "{not json", &store).unwrap_err();
    assert_eq!(not_json.code(), "invalid_input");

    store.insert("Bad Key".to_owned(), json!(1));
    let bad_key = invoke(&host, &source, "{}", &store).unwrap_err();
    assert_eq!(bad_key.code(), "invalid_input");
}
