//! Final overlays, not guest call order, cross the protocol boundary.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use dnd_protocol::{Event, plugin_store::*};
use serde_json::json;
use std::collections::BTreeMap;

#[test]
fn a_sorted_replacement_can_set_before_the_delete_that_frees_capacity() {
    let committed: BTreeMap<_, _> = (0..MAX_PLUGIN_KEYS)
        .map(|n| (format!("m{n:04}"), json!(1)))
        .collect();
    let changes = [
        PluginStoreChange::Set {
            key: "a-new".into(),
            value: json!(2),
        },
        PluginStoreChange::Delete {
            key: "m0000".into(),
        },
    ];
    let saved = committed.clone();
    assert!(validate_store_batch(&changes, &committed).is_ok());
    assert_eq!(committed, saved);
}

#[test]
fn duplicate_and_descending_changes_are_refused_instead_of_reinterpreted() {
    for keys in [["a", "a"], ["z", "a"]] {
        let changes = keys.map(|key| PluginStoreChange::Delete { key: key.into() });
        assert_eq!(
            validate_store_batch(&changes, &BTreeMap::new()),
            Err(PluginStoreError::NonCanonicalChanges)
        );
    }
}

fn sized(bytes: usize) -> serde_json::Value {
    json!("x".repeat(bytes - 2))
}

#[test]
fn byte_quota_is_also_checked_after_all_replacements() {
    let mut committed = BTreeMap::from([("a".into(), json!(0))]);
    for n in 0..16 {
        committed.insert(
            format!("z{n:02}"),
            sized(MAX_PLUGIN_VALUE_BYTES - usize::from(n == 15)),
        );
    }
    let changes = [
        PluginStoreChange::Set {
            key: "a".into(),
            value: sized(MAX_PLUGIN_VALUE_BYTES),
        },
        PluginStoreChange::Set {
            key: "z00".into(),
            value: json!(0),
        },
    ];
    assert!(validate_store_batch(&changes, &committed).is_ok());
    assert_eq!(
        validate_store_batch(
            &[PluginStoreChange::Set {
                key: "extra".into(),
                value: json!(0)
            }],
            &committed
        ),
        Err(PluginStoreError::QuotaBytes)
    );
}

#[test]
fn value_key_depth_number_and_namespace_boundaries_are_explicit() {
    assert!(validate_key(&"a".repeat(MAX_PLUGIN_KEY_BYTES)).is_ok());
    for key in [
        "a".repeat(MAX_PLUGIN_KEY_BYTES + 1),
        "a.".repeat(8) + "a",
        "Upper".into(),
        "a..b".into(),
    ] {
        assert_eq!(validate_key(&key), Err(PluginStoreError::KeyInvalid));
    }
    assert!(validate_value(&sized(MAX_PLUGIN_VALUE_BYTES)).is_ok());
    assert_eq!(
        validate_value(&sized(MAX_PLUGIN_VALUE_BYTES + 1)),
        Err(PluginStoreError::ValueInvalid)
    );
    let mut nested = json!(0);
    for _ in 0..MAX_PLUGIN_VALUE_DEPTH {
        nested = json!([nested]);
    }
    assert!(validate_value(&nested).is_ok());
    assert_eq!(
        validate_value(&json!([nested])),
        Err(PluginStoreError::ValueTooDeep)
    );
    assert_eq!(validate_value(&json!(1.5)), Err(PluginStoreError::NotJson));
    for n in [9_007_199_254_740_991_i64, -9_007_199_254_740_991] {
        assert!(validate_value(&json!(n)).is_ok());
    }
    for n in [9_007_199_254_740_992_i64, -9_007_199_254_740_992] {
        assert_eq!(validate_value(&json!(n)), Err(PluginStoreError::NotJsSafe));
    }
    assert!(validate_namespace(&"a".repeat(64)).is_ok());
    for ns in ["A".repeat(64), "g".repeat(64), "a".repeat(63)] {
        assert_eq!(validate_namespace(&ns), Err(PluginStoreError::Namespace));
    }
}

fn journal(namespace: char, records: Vec<PluginJournalRecord>) -> Event {
    Event::PluginJournalRecorded {
        plugin_sha256: namespace.to_string().repeat(64),
        records,
    }
}
fn record(bytes: usize) -> PluginJournalRecord {
    PluginJournalRecord {
        kind: "a".into(),
        payload: sized(bytes),
    }
}

#[test]
fn logical_budget_has_exact_boundaries_and_spans_event_and_namespace_splits() {
    let mut records = vec![record(MAX_PLUGIN_JOURNAL_PAYLOAD_BYTES); 127];
    let last = MAX_PLUGIN_BATCH_BYTES - 127 * (MAX_PLUGIN_JOURNAL_PAYLOAD_BYTES + 1) - 1;
    records.push(record(last));
    let events = [
        journal('a', records[..64].to_vec()),
        journal('b', records[64..].to_vec()),
    ];
    assert!(validate_event_batch(&events).is_ok());
    records.last_mut().unwrap().payload = sized(last + 1);
    assert_eq!(
        validate_event_batch(&[journal('a', records)]),
        Err(PluginStoreError::BatchBytes)
    );
    let small = PluginJournalRecord {
        kind: "x".into(),
        payload: json!(null),
    };
    let mut events = vec![
        journal('a', vec![small.clone(); 128]),
        journal('b', vec![small.clone(); 128]),
    ];
    assert!(validate_event_batch(&events).is_ok());
    events.push(journal('c', vec![small]));
    assert_eq!(
        validate_event_batch(&events),
        Err(PluginStoreError::JournalCount)
    );
    let changes: Vec<_> = (0..MAX_PLUGIN_CHANGES)
        .map(|n| PluginStoreChange::Delete {
            key: format!("k{n:04}"),
        })
        .collect();
    let mut events = vec![Event::PluginStoreChanged {
        plugin_sha256: "a".repeat(64),
        changes,
    }];
    assert!(validate_event_batch(&events).is_ok());
    events.push(Event::PluginStoreChanged {
        plugin_sha256: "b".repeat(64),
        changes: vec![PluginStoreChange::Delete {
            key: "extra".into(),
        }],
    });
    assert_eq!(
        validate_event_batch(&events),
        Err(PluginStoreError::BatchCount)
    );

    // Neither channel alone exceeds its limit; switching channels must not reset the budget.
    let changes = (0..MAX_PLUGIN_KEYS)
        .map(|n| PluginStoreChange::Set {
            key: format!("k{n:04}"),
            value: sized(1024),
        })
        .collect();
    let events = [
        Event::PluginStoreChanged {
            plugin_sha256: "a".repeat(64),
            changes,
        },
        journal('b', vec![record(MAX_PLUGIN_JOURNAL_PAYLOAD_BYTES); 64]),
    ];
    assert_eq!(
        validate_event_batch(&events),
        Err(PluginStoreError::BatchBytes)
    );
}

#[test]
fn null_delete_and_journal_wire_rules_do_not_hide_invalid_content() {
    let set: PluginStoreChange =
        serde_json::from_value(json!({"op":"set","key":"a","value":null})).unwrap();
    assert!(matches!(
        set,
        PluginStoreChange::Set {
            value: serde_json::Value::Null,
            ..
        }
    ));
    assert!(serde_json::from_value::<PluginStoreChange>(json!({"op":"set","key":"a"})).is_err());
    assert!(
        serde_json::from_value::<PluginStoreChange>(json!({"op":"delete","key":"a","value":null}))
            .is_err()
    );
    assert!(validate_journal(&[record(MAX_PLUGIN_JOURNAL_PAYLOAD_BYTES)]).is_ok());
    assert_eq!(
        validate_journal(&[record(MAX_PLUGIN_JOURNAL_PAYLOAD_BYTES + 1)]),
        Err(PluginStoreError::JournalPayload)
    );
    for kind in ["", "Core.Event", "a..b"] {
        assert_eq!(
            validate_journal(&[PluginJournalRecord {
                kind: kind.into(),
                payload: json!(null)
            }]),
            Err(PluginStoreError::JournalKind)
        );
    }
}
