//! Logical content budget over all plugin facts in one original event batch.

use super::{
    dice::validate_dice_draws,
    model::*,
    validation::{changes_size, journal_size, validate_namespace},
};
use crate::Event;

/// Tracks one EventBatch, including facts split across channels and namespaces.
/// Values/payloads use canonical JSON bytes; keys/kinds use UTF-8 bytes. Envelopes are excluded.
#[derive(Debug, Default)]
pub struct PluginBatchBudget {
    changes: usize,
    records: usize,
    draws: usize,
    bytes: usize,
}

impl PluginBatchBudget {
    /// Checks one fact and reserves its logical content. An error leaves this budget unchanged.
    pub fn include(&mut self, event: &Event) -> Result<(), PluginStoreError> {
        let (changes, records, draws, bytes) = match event {
            Event::PluginStoreChanged {
                plugin_sha256,
                changes,
            } => {
                validate_namespace(plugin_sha256)?;
                (changes.len(), 0, 0, changes_size(changes)?)
            }
            Event::PluginJournalRecorded {
                plugin_sha256,
                records,
            } => {
                validate_namespace(plugin_sha256)?;
                (0, records.len(), 0, journal_size(records)?)
            }
            Event::PluginDiceRolled {
                plugin_sha256,
                draws,
            } => {
                validate_namespace(plugin_sha256)?;
                (0, 0, draws.len(), validate_dice_draws(draws)?)
            }
            _ => return Ok(()),
        };
        let changes = self
            .changes
            .checked_add(changes)
            .ok_or(PluginStoreError::BatchCount)?;
        let records = self
            .records
            .checked_add(records)
            .ok_or(PluginStoreError::JournalCount)?;
        let draws = self
            .draws
            .checked_add(draws)
            .ok_or(PluginStoreError::DiceCount)?;
        let bytes = self
            .bytes
            .checked_add(bytes)
            .ok_or(PluginStoreError::BatchBytes)?;
        if changes > MAX_PLUGIN_CHANGES {
            return Err(PluginStoreError::BatchCount);
        }
        if records > MAX_PLUGIN_JOURNAL_RECORDS {
            return Err(PluginStoreError::JournalCount);
        }
        if draws > MAX_PLUGIN_DICE_DRAWS {
            return Err(PluginStoreError::DiceCount);
        }
        if bytes > MAX_PLUGIN_BATCH_BYTES {
            return Err(PluginStoreError::BatchBytes);
        }
        self.changes = changes;
        self.records = records;
        self.draws = draws;
        self.bytes = bytes;
        Ok(())
    }
}

/// Each BatchRecord gets its own budget; the surrounding database transaction may contain many.
pub fn validate_event_batch(events: &[Event]) -> Result<(), PluginStoreError> {
    let mut budget = PluginBatchBudget::default();
    for event in events {
        budget.include(event)?;
    }
    Ok(())
}
