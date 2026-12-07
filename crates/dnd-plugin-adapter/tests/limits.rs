#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use dnd_plugin_adapter::{EffectLimits, PrepareError, prepare_effects};
use dnd_plugin_host::{SdkEffects, SdkReject};
use dnd_protocol::{
    Event,
    plugin_store::{
        MAX_PLUGIN_BATCH_BYTES, MAX_PLUGIN_BYTES, MAX_PLUGIN_CHANGES,
        MAX_PLUGIN_JOURNAL_PAYLOAD_BYTES, MAX_PLUGIN_JOURNAL_RECORDS, MAX_PLUGIN_VALUE_BYTES,
        PluginStoreError,
    },
};
use serde_json::{Value, json};

#[test]
fn zero_limits_are_not_defaults() {
    assert_eq!(
        EffectLimits::new(0, 1).unwrap_err(),
        PrepareError::InvalidLimits
    );
    assert_eq!(
        EffectLimits::new(1, 0).unwrap_err(),
        PrepareError::InvalidLimits
    );
}

#[test]
fn sdk_count_and_serialized_bytes_are_exact() {
    let namespace = common::namespace();
    let rows = common::empty_rows();
    let effects = SdkEffects {
        store_changes: vec![common::set("a", json!(1))],
        journal_records: vec![common::journal(&namespace, "j", json!(2))],
        cache_writes: vec![common::cache("hint", json!(3))],
        dice_draws: Vec::new(),
    };
    let count = 3;
    let bytes = common::effects_bytes(&effects);

    let prepared = prepare_effects(
        effects.clone(),
        &namespace,
        &rows,
        EffectLimits::new(count, bytes).unwrap(),
    )
    .unwrap();
    assert_eq!(prepared.events.len(), 2);

    let error = prepare_effects(
        effects.clone(),
        &namespace,
        &rows,
        EffectLimits::new(count - 1, bytes).unwrap(),
    )
    .unwrap_err();
    assert_eq!(error, PrepareError::Sdk(SdkReject::EffectsLimit));

    let error = prepare_effects(
        effects,
        &namespace,
        &rows,
        EffectLimits::new(count, bytes - 1).unwrap(),
    )
    .unwrap_err();
    assert_eq!(error, PrepareError::Sdk(SdkReject::EffectsLimit));
}

#[test]
fn protocol_store_change_cap_is_exact() {
    let namespace = common::namespace();
    let rows = common::empty_rows();

    let exact = (0..MAX_PLUGIN_CHANGES)
        .map(|index| common::delete(&format!("d{index:04}")))
        .collect::<Vec<_>>();
    let effects = SdkEffects {
        store_changes: exact,
        ..SdkEffects::default()
    };
    let prepared = prepare_effects(effects, &namespace, &rows, common::high_limits()).unwrap();
    let Event::PluginStoreChanged { changes, .. } = &prepared.events[0] else {
        panic!("store event expected");
    };
    assert_eq!(changes.len(), MAX_PLUGIN_CHANGES);

    let over = (0..=MAX_PLUGIN_CHANGES)
        .map(|index| common::delete(&format!("d{index:04}")))
        .collect::<Vec<_>>();
    let effects = SdkEffects {
        store_changes: over,
        ..SdkEffects::default()
    };
    assert_eq!(
        prepare_effects(effects, &namespace, &rows, common::high_limits()).unwrap_err(),
        PrepareError::Protocol(PluginStoreError::BatchCount)
    );
}

#[test]
fn protocol_journal_record_cap_is_exact() {
    let namespace = common::namespace();
    let rows = common::empty_rows();

    let exact = (0..MAX_PLUGIN_JOURNAL_RECORDS)
        .map(|index| common::journal(&namespace, "j", json!(index)))
        .collect::<Vec<_>>();
    let effects = SdkEffects {
        journal_records: exact,
        ..SdkEffects::default()
    };
    let prepared = prepare_effects(effects, &namespace, &rows, common::high_limits()).unwrap();
    let Event::PluginJournalRecorded { records, .. } = &prepared.events[0] else {
        panic!("journal event expected");
    };
    assert_eq!(records.len(), MAX_PLUGIN_JOURNAL_RECORDS);

    let over = (0..=MAX_PLUGIN_JOURNAL_RECORDS)
        .map(|index| common::journal(&namespace, "j", json!(index)))
        .collect::<Vec<_>>();
    let effects = SdkEffects {
        journal_records: over,
        ..SdkEffects::default()
    };
    assert_eq!(
        prepare_effects(effects, &namespace, &rows, common::high_limits()).unwrap_err(),
        PrepareError::Protocol(PluginStoreError::JournalCount)
    );
}

#[test]
fn protocol_combined_batch_budget_is_exact_at_the_boundary() {
    let namespace = common::namespace();
    let rows = common::empty_rows();
    let store_count = MAX_PLUGIN_BYTES / MAX_PLUGIN_VALUE_BYTES;
    let journal_count = MAX_PLUGIN_BYTES / MAX_PLUGIN_JOURNAL_PAYLOAD_BYTES;

    let store_value = Value::String("a".repeat(MAX_PLUGIN_VALUE_BYTES - 2));
    assert_eq!(
        serde_json::to_vec(&store_value).unwrap().len(),
        MAX_PLUGIN_VALUE_BYTES
    );
    let store_changes = (0..store_count)
        .map(|index| common::set(&format!("s{index:04}"), store_value.clone()))
        .collect::<Vec<_>>();

    let full_payload = Value::String("b".repeat(MAX_PLUGIN_JOURNAL_PAYLOAD_BYTES - 2));
    assert_eq!(
        serde_json::to_vec(&full_payload).unwrap().len(),
        MAX_PLUGIN_JOURNAL_PAYLOAD_BYTES
    );
    let mut records = (0..journal_count)
        .map(|_| common::journal(&namespace, "j", full_payload.clone()))
        .collect::<Vec<_>>();

    let store_logical = store_changes
        .iter()
        .map(|change| change.key.len() + MAX_PLUGIN_VALUE_BYTES)
        .sum::<usize>();
    let journal_overhead = records
        .iter()
        .map(|record| record.kind.len())
        .sum::<usize>();
    let full_journal = records.len() * MAX_PLUGIN_JOURNAL_PAYLOAD_BYTES;
    let total = store_logical + journal_overhead + full_journal;
    let excess = total - MAX_PLUGIN_BATCH_BYTES;
    assert!(excess > 0);
    assert!(excess < MAX_PLUGIN_JOURNAL_PAYLOAD_BYTES);
    let last_size = MAX_PLUGIN_JOURNAL_PAYLOAD_BYTES - excess;
    assert!(last_size > 2);
    records.last_mut().unwrap().payload = Value::String("b".repeat(last_size - 2));
    assert_eq!(
        serde_json::to_vec(&records.last().unwrap().payload)
            .unwrap()
            .len(),
        last_size
    );

    let over_payload = Value::String("b".repeat(last_size - 1));
    assert_eq!(
        serde_json::to_vec(&over_payload).unwrap().len(),
        last_size + 1
    );
    let over_records = {
        let mut values = records.clone();
        values.last_mut().unwrap().payload = over_payload;
        values
    };

    let high = common::limits(4096, 16 * 1024 * 1024);
    let exact = SdkEffects {
        store_changes: store_changes.clone(),
        journal_records: records,
        ..SdkEffects::default()
    };
    let prepared = prepare_effects(exact, &namespace, &rows, high).unwrap();
    assert_eq!(prepared.events.len(), 2);
    let Event::PluginStoreChanged { changes, .. } = &prepared.events[0] else {
        panic!("store event expected");
    };
    assert_eq!(changes.len(), store_count);
    let Event::PluginJournalRecorded { records, .. } = &prepared.events[1] else {
        panic!("journal event expected");
    };
    assert_eq!(records.len(), journal_count);

    let over = SdkEffects {
        store_changes,
        journal_records: over_records,
        ..SdkEffects::default()
    };
    assert_eq!(
        prepare_effects(over, &namespace, &rows, high).unwrap_err(),
        PrepareError::Protocol(PluginStoreError::BatchBytes)
    );
}
