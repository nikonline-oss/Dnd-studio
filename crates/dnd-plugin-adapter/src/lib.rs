//! Bridges SDK-reported effects into protocol facts.
//!
//! This crate performs no I/O and grants no authority: it only revalidates a reported
//! [`SdkEffects`] and maps it into up to two protocol events plus cache writes. Namespace
//! checks cover syntax and a positive generation only; this crate does not prove outcome
//! success, identity, pinning, or freshness. The future caller must still prove actor,
//! fencing, readsets, entropy, outcome success and commit separately.

mod types;

pub use types::{EffectLimits, PrepareError, PreparedEffects};

use dnd_plugin_host::SdkEffects;
use dnd_plugin_host::sdk::{validate_effects, validate_effects_budget};
use dnd_plugin_host::store::PluginNamespace;
use dnd_protocol::{
    Event,
    plugin_store::{
        PluginJournalRecord, PluginStoreChange, PluginStoreRows, validate_event_batch,
        validate_journal, validate_store_batch,
    },
};

/// Revalidates a reported batch and maps it into protocol facts.
///
/// Namespace checks cover syntax and a positive generation only; this function does not prove
/// outcome success, source or archive identity, pinning, or freshness. The store event comes
/// before the journal event. Cache writes stay separate and carry only SDK validation. An error
/// returns no partial output and never changes `committed`; success still requires the future
/// caller to verify outcome success and commit.
pub fn prepare_effects(
    effects: SdkEffects,
    namespace: &PluginNamespace,
    committed: &PluginStoreRows,
    limits: EffectLimits,
) -> Result<PreparedEffects, PrepareError> {
    let namespace = PluginNamespace::new(&namespace.content_sha256, namespace.generation)
        .map_err(|_| PrepareError::NamespaceInvalid)?;

    if !effects.dice_draws.is_empty() {
        return Err(PrepareError::DiceAuditUnavailable);
    }

    validate_effects_budget(&effects, limits.count(), limits.bytes()).map_err(PrepareError::Sdk)?;
    validate_effects(&effects, &namespace, committed).map_err(PrepareError::Sdk)?;

    let store_changes: Vec<PluginStoreChange> = effects
        .store_changes
        .into_iter()
        .map(|change| match change.value {
            Some(value) => PluginStoreChange::Set {
                key: change.key,
                value,
            },
            None => PluginStoreChange::Delete { key: change.key },
        })
        .collect();
    let journal_records: Vec<PluginJournalRecord> = effects
        .journal_records
        .into_iter()
        .map(|record| PluginJournalRecord {
            kind: record.kind,
            payload: record.payload,
        })
        .collect();

    validate_store_batch(&store_changes, committed).map_err(PrepareError::Protocol)?;
    validate_journal(&journal_records).map_err(PrepareError::Protocol)?;

    let plugin_sha256 = namespace.content_sha256;
    let mut events = Vec::with_capacity(2);
    if !store_changes.is_empty() {
        events.push(Event::PluginStoreChanged {
            plugin_sha256: plugin_sha256.clone(),
            changes: store_changes,
        });
    }
    if !journal_records.is_empty() {
        events.push(Event::PluginJournalRecorded {
            plugin_sha256,
            records: journal_records,
        });
    }
    validate_event_batch(&events).map_err(PrepareError::Protocol)?;

    Ok(PreparedEffects {
        events,
        cache_writes: effects.cache_writes,
    })
}
