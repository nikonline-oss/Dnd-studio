//! EV-1.4a: `ctx.dice.roll` from caller-supplied entropy, verified by the host (ADR-0074).
//!
//! The properties: the same pad and expression always give the same faces; a retry of the same
//! attempt cannot bring a different pad; a tampered draw is refused even when its total matches;
//! and an exhausted pad refuses instead of inventing a number.

#![cfg(all(target_os = "linux", unix))]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;

use dnd_plugin_host::host::SdkInput;
use dnd_plugin_host::sdk::{CacheWrite, DiceDraw, StoreChange, validate_effects_budget};
use dnd_plugin_host::{
    AllowedSource, CancelHandle, GuestOutcome, HelperLocation, Host, HostError, HostOutcome,
    HostPolicy, InvokeRequest, JournalRecord, SdkEffects, SdkReject,
};
use serde_json::Value;

fn helper() -> HelperLocation {
    HelperLocation::Explicit(env!("CARGO_BIN_EXE_dnd-plugin-helper").into())
}

fn policy() -> HostPolicy {
    HostPolicy {
        guest_wall_ms: Some(300),
        parent_deadline_ms: Some(2_000),
        vm_bytes: Some(8 * 1024 * 1024),
        stack_bytes: Some(256 * 1024),
        input_bytes: Some(1024 * 1024),
        result_bytes: Some(64 * 1024),
        stderr_bytes: Some(4 * 1024),
        cache_entries: Some(8),
        cache_ttl_ms: Some(1_000),
        effect_count: Some(64),
        effect_bytes: Some(64 * 1024),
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

fn run_with(
    host: &Host,
    source: &str,
    attempt: u64,
    pad: Option<&[u8]>,
) -> Result<HostOutcome, HostError> {
    let source = AllowedSource::internal_fixture("dice-test", source, 1);
    let store = BTreeMap::new();
    host.invoke(InvokeRequest {
        campaign: "campaign-dice",
        attempt,
        source: &source,
        input: "{}",
        sdk: SdkInput {
            view: Some("{}"),
            store: Some(&store),
            dice_pad: pad,
        },
        cancel: CancelHandle::new(),
    })
}

fn number(outcome: &HostOutcome) -> Value {
    serde_json::from_str(&outcome.value.clone().unwrap_or_default()).unwrap()
}

fn real_draw(pad: &[u8], expression: &str) -> DiceDraw {
    let at = 0_usize;
    let mut window = dnd_plugin_host::sdk::dice::Pad::at(pad, at);
    let roll = dnd_plugin_host::sdk::dice::roll(expression, &mut window).unwrap();
    DiceDraw {
        expression: expression.to_owned(),
        offset: at as _,
        bytes: (window.cursor() - at) as _,
        roll,
    }
}

#[test]
fn the_sdk_budget_counts_every_channel_in_count_and_bytes() {
    let mut pad = vec![0_u8; 32];
    pad[0] = 5;
    let effects = SdkEffects {
        store_changes: vec![StoreChange {
            key: "s".to_owned(),
            value: Some(serde_json::json!(1)),
        }],
        journal_records: vec![JournalRecord {
            namespace: "a".repeat(64),
            kind: "note".to_owned(),
            payload: serde_json::json!(true),
        }],
        cache_writes: vec![CacheWrite {
            key: "hint".to_owned(),
            value: serde_json::json!(2),
        }],
        dice_draws: vec![real_draw(&pad, "1d6")],
    };

    let exact_bytes = serde_json::to_vec(&effects.store_changes[0]).unwrap().len()
        + serde_json::to_vec(&effects.journal_records[0])
            .unwrap()
            .len()
        + serde_json::to_vec(&effects.cache_writes[0]).unwrap().len()
        + serde_json::to_vec(&effects.dice_draws[0]).unwrap().len();

    assert!(validate_effects_budget(&effects, 4, exact_bytes).is_ok());
    assert_eq!(
        validate_effects_budget(&effects, 3, exact_bytes).unwrap_err(),
        SdkReject::EffectsLimit
    );
    assert_eq!(
        validate_effects_budget(&effects, 4, exact_bytes - 1).unwrap_err(),
        SdkReject::EffectsLimit
    );

    let dice_bytes = serde_json::to_vec(&effects.dice_draws[0]).unwrap().len();
    let mut without_dice = effects;
    without_dice.dice_draws.clear();
    assert!(validate_effects_budget(&without_dice, 3, exact_bytes - dice_bytes).is_ok());
}

#[test]
fn the_same_pad_produces_the_same_faces() {
    let host = host();
    let pad = vec![9_u8; 512];
    let source = "JSON.stringify(ctx.dice.roll('3d6+2').total + ':' + ctx.dice.roll('1d20').total)";
    let first = run_with(&host, source, 1, Some(&pad)).unwrap();
    let second = run_with(&host, source, 2, Some(&pad)).unwrap();
    // Two different attempts with the same pad: the faces are the pad's, not the attempt's.
    assert_eq!(first.outcome, GuestOutcome::Ok);
    assert_eq!(first.value, second.value);
    assert_eq!(first.effects.dice_draws.len(), 2);
    assert_eq!(first.effects.dice_draws[0].offset, 0);
    assert_eq!(
        first.effects.dice_draws[1].offset, first.effects.dice_draws[0].bytes,
        "draws are recorded back to back"
    );
}

#[test]
fn a_rolled_value_reaches_the_guest_and_the_audit() {
    let host = host();
    let pad = vec![4_u8; 512];
    let outcome = run_with(
        &host,
        "JSON.stringify({ total: ctx.dice.roll('2d6').total })",
        1,
        Some(&pad),
    )
    .unwrap();
    assert_eq!(outcome.outcome, GuestOutcome::Ok);
    let shown = number(&outcome);
    let draw = &outcome.effects.dice_draws[0];
    assert_eq!(shown["total"], draw.roll.total);
    assert_eq!(draw.expression, "2d6");
}

#[test]
fn a_retry_that_brings_different_entropy_is_refused() {
    let host = host();
    let source = "ctx.dice.roll('1d20'); 'rolled'";
    run_with(&host, source, 7, Some(&[1_u8; 128])).unwrap();
    // Same campaign and attempt, different pad: this is exactly how a guest would shop for a
    // better roll by throwing the first one away.
    let error = run_with(&host, source, 7, Some(&[2_u8; 128])).unwrap_err();
    assert_eq!(error.code(), "dice_entropy_reused");
    // The same pad is fine, which is what a genuine re-delivery looks like.
    assert!(run_with(&host, source, 7, Some(&[1_u8; 128])).is_ok());
}

#[test]
fn no_pad_refuses_a_roll_instead_of_inventing_one() {
    let host = host();
    let outcome = run_with(&host, "ctx.dice.roll('1d20')", 1, None).unwrap();
    assert_eq!(outcome.outcome, GuestOutcome::SdkError);
    assert_eq!(outcome.detail.as_deref(), Some("rng_unavailable"));
    assert!(outcome.effects.is_empty());
}

#[test]
fn an_exhausted_pad_refuses_the_whole_batch() {
    let host = host();
    let outcome = run_with(
        &host,
        "ctx.store.set('kept', 1); ctx.dice.roll('10d6'); 'done'",
        1,
        Some(&[3_u8; 16]),
    )
    .unwrap();
    assert_eq!(outcome.outcome, GuestOutcome::SdkError);
    assert_eq!(outcome.detail.as_deref(), Some("rng_unavailable"));
    assert!(outcome.effects.is_empty(), "a refused roll stages nothing");
}

#[test]
fn rng_next_stays_refused_even_with_a_pad() {
    let host = host();
    let outcome = run_with(&host, "ctx.rng.next()", 1, Some(&[8_u8; 128])).unwrap();
    assert_eq!(outcome.outcome, GuestOutcome::SdkError);
    assert_eq!(outcome.detail.as_deref(), Some("rng_unavailable"));
}

#[test]
fn a_reported_draw_the_pad_does_not_produce_is_refused() {
    // The helper never reports a roll the pad does not give; this guard exists for a tampered
    // helper. Choosing the pad keeps the case deterministic: `uniform` takes `x % 6 + 1` from a
    // little-endian u64, and rejects `x` below `2^64 mod 6 == 4`, so 5 is a six and 6 is a one.
    let mut pad = vec![0_u8; 32];
    pad[0] = 5;
    pad[8] = 6;
    let mut window = dnd_plugin_host::sdk::dice::Pad::at(&pad, 0);
    let honest = dnd_plugin_host::sdk::dice::roll("2d6", &mut window).unwrap();
    let dnd_dice::TermDetail::Dice { dice, .. } = &honest.terms[0].term else {
        panic!("2d6 must be a dice term");
    };
    assert_eq!((dice[0].value, dice[1].value), (6, 1), "the pad is fixed");

    // Swap the two faces: the total is unchanged, so a total-only comparison would pass.
    let mut forged = honest.clone();
    let dnd_dice::TermDetail::Dice { dice, .. } = &mut forged.terms[0].term else {
        panic!("2d6 must be a dice term");
    };
    dice[0].value = 1;
    dice[1].value = 6;
    assert_eq!(
        forged.total, honest.total,
        "the substitution keeps the total"
    );

    let mut check = dnd_plugin_host::sdk::dice::Pad::at(&pad, 0);
    dnd_plugin_host::sdk::dice::verify_roll("2d6", &mut check, &honest).unwrap();
    let mut again = dnd_plugin_host::sdk::dice::Pad::at(&pad, 0);
    let error = dnd_plugin_host::sdk::dice::verify_roll("2d6", &mut again, &forged).unwrap_err();
    assert_eq!(error, "dice_mismatch");
}

#[test]
fn the_pad_is_not_visible_to_the_guest() {
    let host = host();
    let outcome = run_with(
        &host,
        "JSON.stringify({ sdk: typeof globalThis.__sdk, boot: typeof globalThis.__sdk_bootstrap, \
         keys: Object.keys(globalThis).filter((k) => k.toLowerCase().includes('pad')).length })",
        1,
        Some(&[7_u8; 64]),
    )
    .unwrap();
    let answer = number(&outcome);
    assert_eq!(answer["sdk"], "undefined");
    assert_eq!(answer["boot"], "undefined");
    assert_eq!(answer["keys"], 0);
}
