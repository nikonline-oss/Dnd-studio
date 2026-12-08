#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use dnd_plugin_adapter::{PrepareError, prepare_effects};
use dnd_plugin_host::sdk::DiceDraw;
use dnd_plugin_host::store::StoreError;
use dnd_plugin_host::{JournalRecord, SdkEffects, SdkReject};
use dnd_protocol::{
    Event,
    plugin_store::{
        MAX_PLUGIN_JOURNAL_PAYLOAD_BYTES, MAX_PLUGIN_KEYS, MAX_PLUGIN_VALUE_BYTES,
        PluginStoreChange, PluginStoreError,
    },
};
use serde_json::{Value, json};

#[test]
fn empty_and_cache_only_prepare_without_events() {
    let namespace = common::namespace();
    let rows = common::empty_rows();

    let prepared = prepare_effects(
        SdkEffects::default(),
        &namespace,
        &rows,
        common::limits(1, 64),
    )
    .unwrap();
    assert!(prepared.events.is_empty());
    assert!(prepared.cache_writes.is_empty());

    let hint = common::cache("hint.score", json!(7));
    let effects = SdkEffects {
        cache_writes: vec![hint.clone()],
        ..SdkEffects::default()
    };
    let prepared = prepare_effects(effects, &namespace, &rows, common::limits(2, 1024)).unwrap();
    assert!(prepared.events.is_empty());
    assert_eq!(prepared.cache_writes, vec![hint]);
}

#[test]
fn store_then_journal_are_deterministic_and_keep_null_delete() {
    let namespace = common::namespace();
    let rows = common::empty_rows();
    let effects = SdkEffects {
        store_changes: vec![
            common::set("a", Value::Null),
            common::delete("b"),
            common::set("c", json!(3)),
        ],
        journal_records: vec![
            common::journal(&namespace, "z-first", json!({"n": 1})),
            common::journal(&namespace, "a-second", json!({"n": 2})),
        ],
        cache_writes: vec![
            common::cache("hint", json!("first")),
            common::cache("hint", json!("second")),
        ],
        dice_draws: Vec::new(),
    };

    let first = prepare_effects(effects.clone(), &namespace, &rows, common::high_limits()).unwrap();
    let second = prepare_effects(effects, &namespace, &rows, common::high_limits()).unwrap();
    assert_eq!(first, second);
    assert_eq!(first.events.len(), 2);
    assert_eq!(
        first.cache_writes,
        vec![
            common::cache("hint", json!("first")),
            common::cache("hint", json!("second")),
        ]
    );

    let Event::PluginStoreChanged {
        plugin_sha256,
        changes,
    } = &first.events[0]
    else {
        panic!("store event must be first");
    };
    assert_eq!(plugin_sha256, &namespace.content_sha256);
    assert_eq!(changes.len(), 3);
    assert!(matches!(
        &changes[0],
        PluginStoreChange::Set { key, value } if key.as_str() == "a" && value.is_null()
    ));
    assert!(matches!(
        &changes[1],
        PluginStoreChange::Delete { key } if key.as_str() == "b"
    ));
    assert!(matches!(
        &changes[2],
        PluginStoreChange::Set { key, value } if key.as_str() == "c" && value == &json!(3)
    ));

    let expected_journal = vec![("z-first", json!({"n": 1})), ("a-second", json!({"n": 2}))];
    for prepared in [&first, &second] {
        let Event::PluginJournalRecorded {
            plugin_sha256,
            records,
        } = &prepared.events[1]
        else {
            panic!("journal event must be second");
        };
        assert_eq!(plugin_sha256, &namespace.content_sha256);
        assert_eq!(
            records
                .iter()
                .map(|record| (record.kind.as_str(), record.payload.clone()))
                .collect::<Vec<_>>(),
            expected_journal
        );
    }
}

#[test]
fn single_channel_success_does_not_emit_an_empty_other_event() {
    let namespace = common::namespace();
    let rows = common::empty_rows();

    let store_only = SdkEffects {
        store_changes: vec![common::set("a", json!(1))],
        ..SdkEffects::default()
    };
    let prepared = prepare_effects(store_only, &namespace, &rows, common::high_limits()).unwrap();
    assert_eq!(prepared.events.len(), 1);
    assert!(matches!(
        &prepared.events[0],
        Event::PluginStoreChanged { .. }
    ));
    assert!(prepared.cache_writes.is_empty());

    let journal_only = SdkEffects {
        journal_records: vec![common::journal(&namespace, "j", json!(1))],
        ..SdkEffects::default()
    };
    let prepared = prepare_effects(journal_only, &namespace, &rows, common::high_limits()).unwrap();
    assert_eq!(prepared.events.len(), 1);
    assert!(matches!(
        &prepared.events[0],
        Event::PluginJournalRecorded { .. }
    ));
    assert!(prepared.cache_writes.is_empty());
}

#[test]
fn namespace_is_revalidated_and_journal_namespace_must_match() {
    let rows = common::empty_rows();
    assert_eq!(
        prepare_effects(
            SdkEffects::default(),
            &common::malformed_namespace(),
            &rows,
            common::high_limits()
        )
        .unwrap_err(),
        PrepareError::NamespaceInvalid
    );
    assert_eq!(
        prepare_effects(
            SdkEffects::default(),
            &common::generation_zero_namespace(),
            &rows,
            common::high_limits()
        )
        .unwrap_err(),
        PrepareError::NamespaceInvalid
    );

    let namespace = common::namespace();
    let effects = SdkEffects {
        journal_records: vec![JournalRecord {
            namespace: "b".repeat(64),
            kind: "j".to_owned(),
            payload: json!(1),
        }],
        ..SdkEffects::default()
    };
    let error = prepare_effects(effects, &namespace, &rows, common::high_limits()).unwrap_err();
    assert_eq!(error, PrepareError::Sdk(SdkReject::JournalNamespace));
}

fn real_draw(pad: &[u8], at: usize, expression: &str) -> (DiceDraw, dnd_protocol::DiceRollDto) {
    let mut window = dnd_plugin_host::sdk::dice::Pad::at(pad, at);
    let roll = dnd_plugin_host::sdk::dice::roll(expression, &mut window).unwrap();
    let dto = dnd_game_core::dice_roll_dto(&roll);
    let draw = DiceDraw {
        expression: expression.to_owned(),
        offset: at as _,
        bytes: (window.cursor() - at) as _,
        roll,
    };
    (draw, dto)
}

#[test]
fn dice_draws_are_converted_from_real_rolls_before_the_journal() {
    let namespace = common::namespace();
    let rows = common::empty_rows();
    let mut pad = vec![0_u8; 32];
    pad[0] = 5;
    pad[8] = 20;
    let (first, first_dto) = real_draw(&pad, 0, "1d6");
    let (second, second_dto) = real_draw(&pad, 8, "1d20");
    let effects = SdkEffects {
        store_changes: vec![common::set("a", json!(1))],
        cache_writes: vec![common::cache("hint", json!(1))],
        dice_draws: vec![first, second],
        journal_records: vec![JournalRecord {
            namespace: namespace.content_sha256.clone(),
            kind: "note".to_owned(),
            payload: json!(true),
        }],
    };
    let prepared = prepare_effects(effects, &namespace, &rows, common::high_limits()).unwrap();

    // Order is store, then the rolls it produced, then the journal that may refer to them.
    assert!(matches!(
        prepared.events[0],
        Event::PluginStoreChanged { .. }
    ));
    let Event::PluginDiceRolled {
        plugin_sha256,
        draws,
    } = &prepared.events[1]
    else {
        panic!("the audit is the second fact, got {:?}", prepared.events);
    };
    assert_eq!(plugin_sha256, &namespace.content_sha256);
    assert_eq!(draws.len(), 2);
    assert_eq!(draws[0].expression, "1d6");
    assert_eq!(draws[0].offset, 0);
    assert_eq!(draws[0].bytes, 8);
    assert_eq!(draws[0].roll, first_dto);
    assert_eq!(draws[1].expression, "1d20");
    assert_eq!(draws[1].offset, 8);
    assert_eq!(draws[1].bytes, 8);
    assert_eq!(draws[1].roll, second_dto);
    // This mapping only copies the roll's wire shape; it does not re-verify the pad.
    assert!(matches!(
        prepared.events[2],
        Event::PluginJournalRecorded { .. }
    ));
}

#[cfg(target_pointer_width = "64")]
#[test]
fn usize_offset_and_bytes_that_do_not_fit_the_protocol_are_refused_without_partial_output() {
    let namespace = common::namespace();
    let mut pad = vec![0_u8; 32];
    pad[0] = 5;
    let too_large = u32::MAX as usize + 1;

    for bytes_overflow in [false, true] {
        let mut rows = common::empty_rows();
        rows.insert("existing".to_owned(), json!({"keep": true}));
        let before = rows.clone();
        let (mut draw, _) = real_draw(&pad, 0, "1d6");
        if bytes_overflow {
            draw.bytes = too_large as _;
        } else {
            draw.offset = too_large as _;
        }
        let effects = SdkEffects {
            store_changes: vec![common::set("a", json!(1))],
            cache_writes: vec![common::cache("hint", json!(2))],
            dice_draws: vec![draw],
            journal_records: vec![common::journal(&namespace, "j", json!(true))],
        };
        let result = prepare_effects(effects, &namespace, &rows, common::high_limits());
        assert_eq!(
            result,
            Err(PrepareError::Protocol(PluginStoreError::DiceInvalid))
        );
        assert_eq!(rows, before);
    }
}

#[test]
fn a_first_draw_that_does_not_start_at_zero_keeps_the_store_unchanged() {
    let namespace = common::namespace();
    let mut rows = common::empty_rows();
    rows.insert("existing".to_owned(), json!({"keep": true}));
    let before = rows.clone();
    let mut pad = vec![0_u8; 32];
    pad[8] = 5;
    let (draw, _) = real_draw(&pad, 8, "1d6");
    let effects = SdkEffects {
        store_changes: vec![common::set("a", json!(1))],
        cache_writes: vec![common::cache("hint", json!(2))],
        dice_draws: vec![draw],
        journal_records: vec![common::journal(&namespace, "j", json!(true))],
    };
    let result = prepare_effects(effects, &namespace, &rows, common::high_limits());
    assert_eq!(
        result,
        Err(PrepareError::Protocol(PluginStoreError::DiceInvalid))
    );
    assert_eq!(rows, before);
}

#[test]
fn final_key_quota_is_checked_on_the_overlay_not_intermediate() {
    let namespace = common::namespace();
    let mut rows = common::empty_rows();
    for index in 0..MAX_PLUGIN_KEYS - 1 {
        rows.insert(format!("k{index:04}"), json!(index));
    }
    rows.insert("z".to_owned(), json!(MAX_PLUGIN_KEYS - 1));
    assert_eq!(rows.len(), MAX_PLUGIN_KEYS);

    let effects = SdkEffects {
        store_changes: vec![common::set("a", json!(1)), common::delete("z")],
        ..SdkEffects::default()
    };
    let prepared = prepare_effects(effects, &namespace, &rows, common::high_limits()).unwrap();
    let Event::PluginStoreChanged { changes, .. } = &prepared.events[0] else {
        panic!("store event expected");
    };
    assert_eq!(changes.len(), 2);
    assert_eq!(changes[0].key(), "a");
    assert_eq!(changes[1].key(), "z");
    assert_eq!(rows.len(), MAX_PLUGIN_KEYS);
    assert!(rows.contains_key("z"));

    let before = rows.clone();
    let over = SdkEffects {
        store_changes: vec![common::set("a", json!(1))],
        ..SdkEffects::default()
    };
    assert_eq!(
        prepare_effects(over, &namespace, &rows, common::high_limits()).unwrap_err(),
        PrepareError::Sdk(SdkReject::Store(StoreError::QuotaKeys))
    );
    assert_eq!(rows, before);
    assert!(!rows.contains_key("a"));
}

#[test]
fn duplicate_and_unsorted_store_keys_are_rejected() {
    let namespace = common::namespace();
    let rows = common::empty_rows();
    for (changes, expected) in [
        (
            vec![common::set("a", json!(1)), common::set("a", json!(2))],
            StoreError::NonCanonicalChanges,
        ),
        (
            vec![common::set("b", json!(1)), common::set("a", json!(1))],
            StoreError::NonCanonicalChanges,
        ),
    ] {
        let effects = SdkEffects {
            store_changes: changes,
            ..SdkEffects::default()
        };
        let error = prepare_effects(effects, &namespace, &rows, common::high_limits()).unwrap_err();
        assert_eq!(error, PrepareError::Sdk(SdkReject::Store(expected)));
    }
}

#[test]
fn malformed_store_journal_and_cache_values_are_rejected() {
    let namespace = common::namespace();
    let rows = common::empty_rows();

    let effects = SdkEffects {
        store_changes: vec![common::set("", json!(1))],
        ..SdkEffects::default()
    };
    assert_eq!(
        prepare_effects(effects, &namespace, &rows, common::high_limits()).unwrap_err(),
        PrepareError::Sdk(SdkReject::Store(StoreError::KeyInvalid))
    );

    let effects = SdkEffects {
        store_changes: vec![common::set("a", common::deeply_nested())],
        ..SdkEffects::default()
    };
    assert!(matches!(
        prepare_effects(effects, &namespace, &rows, common::high_limits()).unwrap_err(),
        PrepareError::Sdk(SdkReject::Store(_))
    ));

    let effects = SdkEffects {
        journal_records: vec![common::journal(&namespace, "Bad", json!(1))],
        ..SdkEffects::default()
    };
    assert_eq!(
        prepare_effects(effects, &namespace, &rows, common::high_limits()).unwrap_err(),
        PrepareError::Sdk(SdkReject::JournalType)
    );

    let effects = SdkEffects {
        journal_records: vec![common::journal(
            &namespace,
            "j",
            json!("x".repeat(MAX_PLUGIN_JOURNAL_PAYLOAD_BYTES)),
        )],
        ..SdkEffects::default()
    };
    assert_eq!(
        prepare_effects(effects, &namespace, &rows, common::high_limits()).unwrap_err(),
        PrepareError::Sdk(SdkReject::JournalPayload)
    );

    let effects = SdkEffects {
        cache_writes: vec![common::cache("", json!(1))],
        ..SdkEffects::default()
    };
    assert_eq!(
        prepare_effects(effects, &namespace, &rows, common::high_limits()).unwrap_err(),
        PrepareError::Sdk(SdkReject::CacheKey)
    );

    let effects = SdkEffects {
        cache_writes: vec![common::cache("hint", common::deeply_nested())],
        ..SdkEffects::default()
    };
    assert!(matches!(
        prepare_effects(effects, &namespace, &rows, common::high_limits()).unwrap_err(),
        PrepareError::Sdk(SdkReject::Store(_))
    ));
}

#[test]
fn floats_and_oversized_store_values_are_rejected() {
    let namespace = common::namespace();
    let rows = common::empty_rows();
    let float = json!(1.5);

    let effects = SdkEffects {
        store_changes: vec![common::set("a", float.clone())],
        ..SdkEffects::default()
    };
    assert_eq!(
        prepare_effects(effects, &namespace, &rows, common::high_limits()).unwrap_err(),
        PrepareError::Sdk(SdkReject::Store(StoreError::NotJson))
    );

    let effects = SdkEffects {
        journal_records: vec![common::journal(&namespace, "j", float.clone())],
        ..SdkEffects::default()
    };
    assert_eq!(
        prepare_effects(effects, &namespace, &rows, common::high_limits()).unwrap_err(),
        PrepareError::Sdk(SdkReject::JournalPayload)
    );

    let effects = SdkEffects {
        cache_writes: vec![common::cache("hint", float)],
        ..SdkEffects::default()
    };
    assert_eq!(
        prepare_effects(effects, &namespace, &rows, common::high_limits()).unwrap_err(),
        PrepareError::Sdk(SdkReject::Store(StoreError::NotJson))
    );

    let oversized = Value::String("v".repeat(MAX_PLUGIN_VALUE_BYTES - 1));
    assert_eq!(
        serde_json::to_vec(&oversized).unwrap().len(),
        MAX_PLUGIN_VALUE_BYTES + 1
    );
    let effects = SdkEffects {
        store_changes: vec![common::set("a", oversized)],
        ..SdkEffects::default()
    };
    assert_eq!(
        prepare_effects(effects, &namespace, &rows, common::high_limits()).unwrap_err(),
        PrepareError::Sdk(SdkReject::Store(StoreError::ValueTooLarge))
    );
}

#[test]
fn wide_integers_are_refused_for_durable_facts_but_not_cache() {
    let namespace = common::namespace();
    let rows = common::empty_rows();
    let wide = json!(9_007_199_254_740_993u64);

    let effects = SdkEffects {
        store_changes: vec![common::set("wide", wide.clone())],
        ..SdkEffects::default()
    };
    assert_eq!(
        prepare_effects(effects, &namespace, &rows, common::high_limits()).unwrap_err(),
        PrepareError::Protocol(PluginStoreError::NotJsSafe)
    );

    let effects = SdkEffects {
        cache_writes: vec![common::cache("hint", wide.clone())],
        ..SdkEffects::default()
    };
    let prepared = prepare_effects(effects, &namespace, &rows, common::high_limits()).unwrap();
    assert!(prepared.events.is_empty());
    assert_eq!(prepared.cache_writes[0].value, wide);

    let effects = SdkEffects {
        journal_records: vec![common::journal(&namespace, "j", wide)],
        ..SdkEffects::default()
    };
    assert_eq!(
        prepare_effects(effects, &namespace, &rows, common::high_limits()).unwrap_err(),
        PrepareError::Protocol(PluginStoreError::JournalPayload)
    );
}

#[test]
fn late_protocol_failure_returns_no_prepared_effects_or_row_changes() {
    let namespace = common::namespace();
    let mut rows = common::empty_rows();
    rows.insert("existing".to_owned(), json!({"keep": true}));
    let original = rows.clone();
    let wide = json!(9_007_199_254_740_993u64);

    let effects = SdkEffects {
        store_changes: vec![common::set("a", json!(1))],
        cache_writes: vec![common::cache("hint", json!(2))],
        journal_records: vec![common::journal(&namespace, "j", wide)],
        ..SdkEffects::default()
    };
    let result = prepare_effects(effects, &namespace, &rows, common::high_limits());
    assert_eq!(
        result,
        Err(PrepareError::Protocol(PluginStoreError::JournalPayload))
    );
    assert_eq!(rows, original);
}

#[test]
fn error_display_and_code_do_not_echo_bad_keys_or_payloads() {
    let namespace = common::namespace();
    let rows = common::empty_rows();

    let bad_key = format!("BAD KEY {}", "x".repeat(4096));
    let effects = SdkEffects {
        store_changes: vec![common::set(&bad_key, json!(1))],
        ..SdkEffects::default()
    };
    let error = prepare_effects(effects, &namespace, &rows, common::high_limits()).unwrap_err();
    let display = error.to_string();
    assert_eq!(display, error.code());
    assert!(!display.contains(&bad_key));
    assert!(!error.code().contains(&bad_key));

    let payload = format!("secret-{}", "p".repeat(MAX_PLUGIN_JOURNAL_PAYLOAD_BYTES));
    let effects = SdkEffects {
        journal_records: vec![common::journal(&namespace, "j", json!(payload.clone()))],
        ..SdkEffects::default()
    };
    let error = prepare_effects(effects, &namespace, &rows, common::high_limits()).unwrap_err();
    let display = error.to_string();
    assert_eq!(display, error.code());
    assert!(!display.contains(&payload));
    assert!(!error.code().contains(&payload));
}
