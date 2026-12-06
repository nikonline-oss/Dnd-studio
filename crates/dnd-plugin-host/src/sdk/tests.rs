#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::time::Duration;

use serde_json::{Value, json};

use crate::store::{self, PluginNamespace, StoreError};

use super::*;

const SHA: &str = "00000000000000000000000000000000000000000000000000000000000000aa";

fn namespace() -> PluginNamespace {
    PluginNamespace::new(SHA, 1).unwrap()
}

fn state() -> SdkState {
    SdkState::new(
        namespace(),
        BTreeMap::new(),
        8,
        Duration::from_secs(30),
        4096,
        1024 * 1024,
    )
}

fn envelope(answer: &str) -> Value {
    serde_json::from_str(answer).unwrap()
}

#[test]
fn a_staged_batch_is_reported_in_a_deterministic_order() {
    let mut state = state();
    state.dispatch("store.set", "b", "2");
    state.dispatch("store.set", "a", "1");
    state.dispatch("store.delete", "c", "");
    state.dispatch("cache.set", "hint", "\"derived\"");
    state.dispatch("journal.record", "trap.triggered", "{\"dc\":13}");
    let effects = state.effects();
    let keys: Vec<&str> = effects
        .store_changes
        .iter()
        .map(|change| change.key.as_str())
        .collect();
    assert_eq!(keys, ["a", "b", "c"]);
    assert_eq!(effects.journal_records[0].namespace, SHA);
    assert_eq!(effects.journal_records[0].kind, "trap.triggered");
    assert_eq!(effects.cache_writes.len(), 1);
    assert!(validate_effects(&effects, &namespace(), &BTreeMap::new()).is_ok());
}

#[test]
fn the_first_refusal_empties_the_whole_batch() {
    let mut state = state();
    assert_eq!(
        envelope(&state.dispatch("store.set", "kept", "1"))["ok"],
        true
    );
    let refused = envelope(&state.dispatch("store.set", "Bad Key", "1"));
    assert_eq!(refused["ok"], false);
    assert_eq!(refused["code"], "key_invalid");
    assert_eq!(state.poisoned(), Some("key_invalid"));
    assert!(state.effects().is_empty());
    // Later calls keep failing instead of silently succeeding.
    let later = envelope(&state.dispatch("store.set", "fine", "1"));
    assert_eq!(later["code"], "key_invalid");
    assert!(state.effects().is_empty());
}

#[test]
fn dice_refuse_without_a_pad_and_rng_next_always_refuses() {
    // No entropy supplied: the honest answer is a refusal, not a number nobody can verify.
    let mut no_pad = state();
    assert_eq!(
        envelope(&no_pad.dispatch("dice.roll", "1d20", ""))["code"],
        "rng_unavailable"
    );
    assert_eq!(no_pad.poisoned(), Some("rng_unavailable"));

    // `rng.next` has no audited form, so it stays refused even with a pad.
    let mut padded = state().with_dice_pad(vec![7; 64]);
    assert_eq!(
        envelope(&padded.dispatch("rng.next", "", ""))["code"],
        "rng_unavailable"
    );
}

#[test]
fn a_padded_draw_is_reproducible_and_recorded() {
    let pad = vec![3_u8; 256];
    let mut first = state().with_dice_pad(pad.clone());
    let mut second = state().with_dice_pad(pad);
    let one = envelope(&first.dispatch("dice.roll", "2d6+3", ""));
    let two = envelope(&second.dispatch("dice.roll", "2d6+3", ""));
    assert_eq!(one["ok"], true);
    assert_eq!(one, two, "the same pad produces the same roll");
    let draws = first.effects().dice_draws;
    assert_eq!(draws.len(), 1);
    assert_eq!(draws[0].expression, "2d6+3");
    assert_eq!(draws[0].offset, 0);
    assert!(draws[0].bytes >= 16, "two dice consume at least two u64");
}

#[test]
fn a_draw_that_runs_past_the_pad_is_refused() {
    let mut state = state().with_dice_pad(vec![1; 8]);
    let answer = envelope(&state.dispatch("dice.roll", "10d6", ""));
    assert_eq!(answer["code"], "rng_unavailable");
    assert!(state.effects().is_empty());
}

#[test]
fn a_field_expression_is_refused_rather_than_guessed() {
    let mut state = state().with_dice_pad(vec![2; 256]);
    assert_eq!(
        envelope(&state.dispatch("dice.roll", "1d20+@str", ""))["code"],
        "dice_expression_invalid"
    );
}

#[test]
fn journal_labels_and_payloads_are_bounded() {
    let mut labels = state();
    assert_eq!(
        envelope(&labels.dispatch("journal.record", "Core.Event", "{}"))["code"],
        "journal_type_invalid"
    );
    assert!(labels.effects().is_empty());

    let mut payloads = state();
    let payload = json!({ "text": "x".repeat(MAX_JOURNAL_PAYLOAD_BYTES) }).to_string();
    assert_eq!(
        envelope(&payloads.dispatch("journal.record", "trap.triggered", &payload))["code"],
        "journal_payload_invalid"
    );
    assert!(payloads.effects().is_empty());
}

#[test]
fn a_reported_batch_is_validated_again_against_the_committed_rows() {
    let effects = SdkEffects {
        store_changes: vec![StoreChange {
            key: "a".to_owned(),
            value: Some(json!(1)),
        }],
        journal_records: vec![JournalRecord {
            namespace: SHA.to_owned(),
            kind: "trap.triggered".to_owned(),
            payload: json!({}),
        }],
        cache_writes: Vec::new(),
        dice_draws: Vec::new(),
    };
    assert!(validate_effects(&effects, &namespace(), &BTreeMap::new()).is_ok());

    let foreign = SdkEffects {
        journal_records: vec![JournalRecord {
            namespace: "b".repeat(64),
            kind: "trap.triggered".to_owned(),
            payload: json!({}),
        }],
        ..SdkEffects::default()
    };
    assert_eq!(
        validate_effects(&foreign, &namespace(), &BTreeMap::new()),
        Err(SdkReject::JournalNamespace)
    );

    let bad_key = SdkEffects {
        store_changes: vec![StoreChange {
            key: "Bad Key".to_owned(),
            value: Some(json!(1)),
        }],
        ..SdkEffects::default()
    };
    assert_eq!(
        validate_effects(&bad_key, &namespace(), &BTreeMap::new()),
        Err(SdkReject::Store(StoreError::KeyInvalid))
    );
}

#[test]
fn a_cache_hint_outside_the_value_rules_is_refused_by_the_host_too() {
    let effects = SdkEffects {
        cache_writes: vec![CacheWrite {
            key: "hint".to_owned(),
            value: json!("x".repeat(store::MAX_VALUE_BYTES + 1)),
        }],
        ..SdkEffects::default()
    };
    assert_eq!(
        validate_effects(&effects, &namespace(), &BTreeMap::new()),
        Err(SdkReject::Store(StoreError::ValueTooLarge))
    );
}

#[test]
fn quotas_are_checked_on_the_resulting_state_not_on_one_write() {
    let mut committed = BTreeMap::new();
    for index in 0..store::MAX_KEYS_PER_PACKAGE {
        committed.insert(format!("key{index}"), json!(1));
    }
    let over = SdkEffects {
        store_changes: vec![StoreChange {
            key: "one-more".to_owned(),
            value: Some(json!(1)),
        }],
        ..SdkEffects::default()
    };
    assert_eq!(
        validate_effects(&over, &namespace(), &committed),
        Err(SdkReject::Store(StoreError::QuotaKeys))
    );
}
