#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::*;
use serde_json::{Value, json};

#[test]
fn a_null_is_a_stored_value_not_a_tombstone() {
    let set = PluginStoreChange::Set {
        key: "a".to_owned(),
        value: Value::Null,
    };
    let json = serde_json::to_string(&set).unwrap();
    assert!(json.contains("\"op\":\"set\""));
    let delete = PluginStoreChange::Delete {
        key: "a".to_owned(),
    };
    assert!(
        serde_json::to_string(&delete)
            .unwrap()
            .contains("\"op\":\"delete\"")
    );
}

#[test]
fn keys_values_and_quotas_are_checked() {
    assert_eq!(validate_key("Bad Key"), Err(PluginStoreError::KeyInvalid));
    assert!(validate_key("notes.count").is_ok());
    assert_eq!(
        validate_value(&json!(9_007_199_254_740_992_i64)),
        Err(PluginStoreError::NotJsSafe)
    );
    assert!(validate_value(&json!({"a": [1, 2]})).is_ok());
}

#[test]
fn a_batch_counts_the_prospective_state() {
    let mut committed = std::collections::BTreeMap::new();
    for index in 0..MAX_PLUGIN_KEYS {
        committed.insert(format!("key{index}"), json!(1));
    }
    let over = [PluginStoreChange::Set {
        key: "one-more".to_owned(),
        value: json!(1),
    }];
    assert_eq!(
        validate_store_batch(&over, &committed),
        Err(PluginStoreError::QuotaKeys)
    );
    // Deleting one key first frees the room.
    let swap = [
        PluginStoreChange::Delete {
            key: "key0".to_owned(),
        },
        PluginStoreChange::Set {
            key: "one-more".to_owned(),
            value: json!(1),
        },
    ];
    assert!(validate_store_batch(&swap, &committed).is_ok());
}

#[test]
fn journal_labels_and_counts_are_checked() {
    assert_eq!(
        validate_journal(&[PluginJournalRecord {
            kind: "Core.Event".to_owned(),
            payload: json!({}),
        }]),
        Err(PluginStoreError::JournalKind)
    );
    assert!(
        validate_journal(&[PluginJournalRecord {
            kind: "trap.triggered".to_owned(),
            payload: json!({"dc": 13}),
        }])
        .is_ok()
    );
}
