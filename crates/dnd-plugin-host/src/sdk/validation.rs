//! Shared validation of journal/cache values and complete reported batches.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::store::{self, PluginNamespace, StoreError};

use super::limits::Counter;
use super::{MAX_JOURNAL_PAYLOAD_BYTES, MAX_JOURNAL_TYPE_BYTES, SdkEffects, SdkReject};

/// Independently checks the final batch's wire bytes and entry count. Store overwrites were
/// deduplicated before reporting; only the helper can account for that complete call history.
pub fn validate_effects_budget(
    effects: &SdkEffects,
    count: usize,
    bytes: usize,
) -> Result<(), SdkReject> {
    let mut budget = Counter::new(count, bytes);
    for effect in &effects.store_changes {
        budget
            .reserve(effect)
            .map_err(|_| SdkReject::EffectsLimit)?;
    }
    for effect in &effects.journal_records {
        budget
            .reserve(effect)
            .map_err(|_| SdkReject::EffectsLimit)?;
    }
    for effect in &effects.cache_writes {
        budget
            .reserve(effect)
            .map_err(|_| SdkReject::EffectsLimit)?;
    }
    for draw in &effects.dice_draws {
        budget.reserve(draw).map_err(|_| SdkReject::EffectsLimit)?;
    }
    Ok(())
}

/// Checks a journal label and payload against their budgets and JSON rules.
///
/// The helper stamps the namespace from the invocation; [`validate_effects`] compares a reported
/// record against it, which is where a foreign namespace is refused.
#[must_use]
pub fn journal_problem(kind: &str, payload: &Value) -> Option<SdkReject> {
    if !valid_journal_type(kind) {
        return Some(SdkReject::JournalType);
    }
    match store::canonical_size(payload) {
        Ok(bytes) if bytes <= MAX_JOURNAL_PAYLOAD_BYTES => None,
        // Too large, too deep or not JSON: the record is refused with one payload code, because a
        // journal payload is opaque data rather than a store value with keys and quotas.
        Ok(_) | Err(_) => Some(SdkReject::JournalPayload),
    }
}

/// A cache hint is derived data, but it is still a JSON value with the store's encoding rules:
/// the same size and depth bounds apply, so the helper and the host cannot disagree about it.
pub(super) fn check_hint(value: &Value) -> Result<(), StoreError> {
    store::check_value(value)
}

/// Validates a reported batch against the namespace and the committed rows the guest was given.
///
/// Keys and values use the overlay's shared rules; quotas apply once to the complete final state,
/// because sorted reporting does not preserve guest call order. No committed row is changed.
pub fn validate_effects(
    effects: &SdkEffects,
    namespace: &PluginNamespace,
    committed: &BTreeMap<String, Value>,
) -> Result<(), SdkReject> {
    store::validate_changes(
        committed,
        effects
            .store_changes
            .iter()
            .map(|change| (change.key.as_str(), change.value.as_ref())),
    )
    .map_err(SdkReject::Store)?;
    for record in &effects.journal_records {
        if record.namespace != namespace.content_sha256 {
            return Err(SdkReject::JournalNamespace);
        }
        if let Some(problem) = journal_problem(&record.kind, &record.payload) {
            return Err(problem);
        }
    }
    for write in &effects.cache_writes {
        store::validate_key(&write.key).map_err(|_| SdkReject::CacheKey)?;
        check_hint(&write.value).map_err(SdkReject::Store)?;
    }
    Ok(())
}

fn valid_journal_type(kind: &str) -> bool {
    let mut bytes = kind.bytes();
    let first = bytes.next();
    !kind.is_empty()
        && kind.len() <= MAX_JOURNAL_TYPE_BYTES
        && !kind.contains("..")
        && first.is_some_and(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        && bytes.all(|byte| {
            byte.is_ascii_lowercase()
                || byte.is_ascii_digit()
                || byte == b'.'
                || byte == b'_'
                || byte == b'-'
        })
}
