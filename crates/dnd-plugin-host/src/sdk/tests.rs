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
fn dice_and_rng_refuse_with_a_stable_code() {
    for operation in ["dice.roll", "rng.next"] {
        let mut state = state();
        let answer = envelope(&state.dispatch(operation, "1d20", "{}"));
        assert_eq!(answer["code"], "rng_unavailable", "{operation}");
        assert_eq!(state.poisoned(), Some("rng_unavailable"));
    }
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
