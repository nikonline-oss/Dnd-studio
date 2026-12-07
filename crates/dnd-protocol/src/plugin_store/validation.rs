//! One set of shape and final-state rules for batch admission, projection and reload.

use super::model::*;
use crate::patch::{PatchError, canonical_value};
use serde_json::Value;
use std::collections::BTreeMap;

/// Checks a nonempty segmented store key.
pub fn validate_key(key: &str) -> Result<(), PluginStoreError> {
    if key.is_empty() || key.len() > MAX_PLUGIN_KEY_BYTES {
        return Err(PluginStoreError::KeyInvalid);
    }
    let mut count = 0;
    for segment in key.split('.') {
        count += 1;
        if count > MAX_PLUGIN_KEY_SEGMENTS
            || segment.is_empty()
            || !segment
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
        {
            return Err(PluginStoreError::KeyInvalid);
        }
    }
    Ok(())
}

/// Checks depth, JS-safe integer encoding and per-value bytes.
pub fn validate_value(value: &Value) -> Result<(), PluginStoreError> {
    value_size(value, MAX_PLUGIN_VALUE_BYTES).map(|_| ())
}

pub(super) fn value_size(value: &Value, limit: usize) -> Result<usize, PluginStoreError> {
    check_depth(value, 0)?;
    let bytes = canonical_value(value).map_err(|error| match error {
        PatchError::IntegerOutOfRange => PluginStoreError::NotJsSafe,
        PatchError::Float => PluginStoreError::NotJson,
        PatchError::TooDeep => PluginStoreError::ValueTooDeep,
        _ => PluginStoreError::ValueInvalid,
    })?;
    if bytes.len() > limit {
        return Err(PluginStoreError::ValueInvalid);
    }
    Ok(bytes.len())
}

fn check_depth(value: &Value, depth: u32) -> Result<(), PluginStoreError> {
    if depth > MAX_PLUGIN_VALUE_DEPTH {
        return Err(PluginStoreError::ValueTooDeep);
    }
    match value {
        Value::Array(values) => {
            for value in values {
                check_depth(value, depth + 1)?;
            }
        }
        Value::Object(values) => {
            for value in values.values() {
                check_depth(value, depth + 1)?;
            }
        }
        _ => {}
    }
    Ok(())
}

pub(super) fn changes_size(changes: &[PluginStoreChange]) -> Result<usize, PluginStoreError> {
    if changes.len() > MAX_PLUGIN_CHANGES {
        return Err(PluginStoreError::BatchCount);
    }
    let mut previous: Option<&str> = None;
    let mut bytes = 0;
    for change in changes {
        let key = change.key();
        validate_key(key)?;
        if previous.is_some_and(|p| p >= key) {
            return Err(PluginStoreError::NonCanonicalChanges);
        }
        previous = Some(key);
        bytes += key.len();
        if let PluginStoreChange::Set { value, .. } = change {
            bytes += value_size(value, MAX_PLUGIN_VALUE_BYTES)?;
        }
        if bytes > MAX_PLUGIN_BATCH_BYTES {
            return Err(PluginStoreError::BatchBytes);
        }
    }
    Ok(bytes)
}

/// Validates a final overlay without changing the committed rows.
/// Reporting is sorted by key, so intermediate states do not describe guest call order.
pub fn validate_store_batch(
    changes: &[PluginStoreChange],
    committed: &BTreeMap<String, Value>,
) -> Result<(), PluginStoreError> {
    changes_size(changes)?;
    let mut state = committed.clone();
    for change in changes {
        match change {
            PluginStoreChange::Set { key, value } => {
                state.insert(key.clone(), value.clone());
            }
            PluginStoreChange::Delete { key } => {
                state.remove(key);
            }
        }
    }
    if state.len() > MAX_PLUGIN_KEYS {
        return Err(PluginStoreError::QuotaKeys);
    }
    let mut bytes = 0;
    for (key, value) in &state {
        validate_key(key)?;
        bytes += value_size(value, MAX_PLUGIN_VALUE_BYTES)?;
        if bytes > MAX_PLUGIN_BYTES {
            return Err(PluginStoreError::QuotaBytes);
        }
    }
    Ok(())
}

/// Checks journal labels, payloads, record count and logical content.
pub fn validate_journal(records: &[PluginJournalRecord]) -> Result<(), PluginStoreError> {
    journal_size(records).map(|_| ())
}

pub(super) fn journal_size(records: &[PluginJournalRecord]) -> Result<usize, PluginStoreError> {
    if records.len() > MAX_PLUGIN_JOURNAL_RECORDS {
        return Err(PluginStoreError::JournalCount);
    }
    let mut bytes = 0;
    for record in records {
        let mut chars = record.kind.bytes();
        if record.kind.len() > MAX_PLUGIN_JOURNAL_KIND_BYTES
            || record.kind.contains("..")
            || !chars
                .next()
                .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            || !chars.all(|b| {
                b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
            })
        {
            return Err(PluginStoreError::JournalKind);
        }
        bytes += record.kind.len()
            + value_size(&record.payload, MAX_PLUGIN_JOURNAL_PAYLOAD_BYTES)
                .map_err(|_| PluginStoreError::JournalPayload)?;
        if bytes > MAX_PLUGIN_BATCH_BYTES {
            return Err(PluginStoreError::BatchBytes);
        }
    }
    Ok(bytes)
}

/// Checks a lowercase SHA-256 content namespace.
pub fn validate_namespace(namespace: &str) -> Result<(), PluginStoreError> {
    if namespace.len() == 64
        && namespace
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        Ok(())
    } else {
        Err(PluginStoreError::Namespace)
    }
}
