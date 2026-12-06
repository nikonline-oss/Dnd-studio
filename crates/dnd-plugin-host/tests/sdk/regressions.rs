//! Public regressions for the EV-1.2 batch review; uses the existing real-helper harness.
use super::*;
use dnd_plugin_host::sdk::validate_effects;
use dnd_plugin_host::store::{MAX_KEYS_PER_PACKAGE, MAX_VALUE_BYTES};
use dnd_plugin_host::{GuestReport, InvocationId, PluginNamespace, SdkEffects, StoreChange};

fn assert_sdk_refusal(source: &str, code: &str) {
    let source = format!(
        "ctx.store.set('kept', 1); ctx.cache.set('hint', 1); \
         ctx.journal.record('before', {{}}); try {{ {source} }} catch (error) {{ }} \
         try {{ ctx.store.set('later', 2); }} catch (error) {{ }} 'caught'"
    );
    let outcome = run(&host(), &source);
    assert_eq!(outcome.outcome, GuestOutcome::SdkError, "{source}");
    assert_eq!(outcome.detail.as_deref(), Some(code), "{source}");
    assert!(outcome.value.is_none());
    assert!(
        outcome.effects.is_empty(),
        "{source}: {:?}",
        outcome.effects
    );
}

#[test]
fn caught_non_string_keys_and_labels_discard_all_effects() {
    for source in [
        "ctx.store.get(1)",
        "ctx.store.set(1, 2)",
        "ctx.store.delete(1)",
        "ctx.cache.get(1)",
        "ctx.cache.set(1, 2)",
    ] {
        assert_sdk_refusal(source, "key_invalid");
    }
    assert_sdk_refusal("ctx.journal.record(1, {})", "journal_type_invalid");
}

#[test]
fn caught_serialization_refusals_discard_all_effects() {
    for expression in [
        "undefined",
        "(() => 1)",
        "Symbol('x')",
        "1n",
        "NaN",
        "Infinity",
        "-Infinity",
        "(() => { const x = {}; x.self = x; return x; })()",
        "({ get x() { throw new Error('getter'); } })",
        "({ toJSON() { throw new Error('conversion'); } })",
    ] {
        for operation in [
            "ctx.store.set('bad',",
            "ctx.cache.set('bad',",
            "ctx.journal.record('bad',",
        ] {
            assert_sdk_refusal(&format!("{operation} {expression})"), "not_json");
        }
    }
}

#[test]
fn local_refusals_keep_the_first_rust_or_prelude_error() {
    assert_sdk_refusal(
        "try { ctx.store.set('Bad Key', 1); } catch (error) {} ctx.store.set('bad', undefined)",
        "key_invalid",
    );
    assert_sdk_refusal(
        "try { ctx.store.set('bad', undefined); } catch (error) {} ctx.store.set(1, 2)",
        "not_json",
    );
}

#[test]
fn guest_mutation_of_intrinsics_cannot_replace_sdk_validation() {
    assert_sdk_refusal(
        "JSON.stringify = () => '1'; ctx.store.set('bad', undefined)",
        "not_json",
    );
    assert_sdk_refusal(
        "JSON.parse = () => ({ok:true}); ctx.store.set('Bad Key', 1)",
        "key_invalid",
    );
    assert_sdk_refusal(
        "Number.isFinite = () => true; ctx.store.set('bad', NaN)",
        "not_json",
    );
    assert_sdk_refusal(
        "globalThis.Error = () => { throw 'replaced'; }; ctx.store.set(1, 2)",
        "key_invalid",
    );
    let outcome = run(
        &host(),
        "JSON.stringify = () => '99'; ctx.store.set('a', 1); 'ok'",
    );
    assert_eq!(outcome.outcome, GuestOutcome::Ok);
    assert_eq!(outcome.effects.store_changes[0].value, Some(json!(1)));
}

#[test]
fn successful_json_stringify_conversions_keep_their_existing_meaning() {
    let outcome = run(
        &host(),
        "ctx.store.set('a', {omitted: undefined, array: [undefined, NaN], toJSON() { return {array: this.array}; }}); 'ok'",
    );
    assert_eq!(outcome.outcome, GuestOutcome::Ok);
    assert_eq!(
        outcome.effects.store_changes[0].value,
        Some(json!({"array":[null,null]}))
    );
}

#[test]
fn a_dice_expression_is_refused_before_any_coercion() {
    // The object's `toString` throws: if the prelude coerced the argument, that error would surface
    // as a plain guest exception instead of a recorded SDK refusal.
    assert_sdk_refusal(
        "ctx.dice.roll({ toString() { throw new Error('coercion'); } })",
        "dice_expression_invalid",
    );
}

#[test]
fn dice_without_entropy_refuses_instead_of_inventing_a_roll() {
    // `run` passes no pad, so a well-formed expression still has no source of numbers.
    assert_sdk_refusal("ctx.dice.roll('1d20')", "rng_unavailable");
}

#[test]
fn budget_failures_still_outrank_caught_local_refusals() {
    for (tail, expected) in [
        ("while (true) {}", GuestOutcome::Interrupt),
        ("(function f() { return f(); })()", GuestOutcome::StackLimit),
        (
            "const keep = []; while (true) { keep.push(new Array(100000).fill(1)); }",
            GuestOutcome::MemoryLimit,
        ),
    ] {
        let source = format!(
            "ctx.store.set('kept', 1); try {{ ctx.store.set(1, 2); }} catch (error) {{}} {tail}"
        );
        let outcome = run(&host(), &source);
        assert_eq!(outcome.outcome, expected);
        assert!(outcome.effects.is_empty());
    }
}

#[test]
fn null_is_a_value_after_the_helper_frame_and_delete_is_a_tombstone() {
    let outcome = run(
        &host(),
        "ctx.store.set('nullable', null); String(ctx.store.get('nullable') === null)",
    );
    assert_eq!(outcome.outcome, GuestOutcome::Ok);
    assert_eq!(value(&outcome), "true");
    assert_eq!(outcome.effects.store_changes[0].value, Some(Value::Null));
    let store = BTreeMap::from([("nullable".to_owned(), Value::Null)]);
    let source = AllowedSource::internal_fixture(
        "sdk-null",
        "const wasNull = ctx.store.get('nullable') === null; ctx.store.delete('nullable'); String(wasNull && ctx.store.get('nullable') === undefined)",
        1,
    );
    let deleted = invoke(&host(), &source, "{}", &store).unwrap();
    assert_eq!(deleted.outcome, GuestOutcome::Ok);
    assert_eq!(value(&deleted), "true");
    assert_eq!(deleted.effects.store_changes[0].value, None);
    assert_eq!(store["nullable"], Value::Null);
}

#[test]
fn store_change_wire_tags_distinguish_set_null_from_delete() {
    for (value, encoded) in [
        (
            Some(Value::Null),
            json!({"op":"set","key":"a","value":null}),
        ),
        (Some(json!(1)), json!({"op":"set","key":"a","value":1})),
        (None, json!({"op":"delete","key":"a"})),
    ] {
        let change = StoreChange {
            key: "a".to_owned(),
            value,
        };
        assert_eq!(serde_json::to_value(&change).unwrap(), encoded);
        assert_eq!(
            serde_json::from_value::<StoreChange>(encoded).unwrap(),
            change
        );
    }
}

#[test]
fn ambiguous_or_malformed_store_change_wire_is_refused() {
    for text in [
        r#"{"key":"a","value":null}"#,
        r#"{"op":"set","key":"a"}"#,
        r#"{"op":"set","value":null}"#,
        r#"{"op":"delete","key":"a","value":null}"#,
        r#"{"op":"delete","key":"a","extra":0}"#,
        r#"{"op":"unknown","key":"a"}"#,
        r#"{"op":"set","key":"a","value":0,"value":1}"#,
        r#"{"op":"delete","key":"a","key":"b"}"#,
        r#"{"op":"delete","op":"set","key":"a","value":0}"#,
    ] {
        assert!(serde_json::from_str::<StoreChange>(text).is_err(), "{text}");
    }
}

#[test]
fn legacy_report_version_is_fenced_even_without_store_changes() {
    let invocation = InvocationId {
        attempt: 1,
        generation: 1,
        package_sha256: "a".repeat(64),
        input_sha256: "b".repeat(64),
    };
    let current = GuestReport::new(invocation.clone(), GuestOutcome::Ok);
    assert!(current.matches(&invocation));
    let mut legacy = serde_json::to_value(current).unwrap();
    legacy["version"] = json!(2);
    assert!(
        !serde_json::from_value::<GuestReport>(legacy)
            .unwrap()
            .matches(&invocation)
    );
}

fn full_key_store() -> BTreeMap<String, Value> {
    let mut store: BTreeMap<_, _> = (0..MAX_KEYS_PER_PACKAGE - 1)
        .map(|i| (format!("k{i:04}"), json!(1)))
        .collect();
    store.insert("z".to_owned(), json!(1));
    store
}

fn near_byte_limit_store() -> BTreeMap<String, Value> {
    let mut store: BTreeMap<_, _> = (0..15)
        .map(|i| (format!("f{i:02}"), json!("x".repeat(MAX_VALUE_BYTES - 2))))
        .collect();
    store.insert("a".to_owned(), json!("x".repeat(20_000)));
    store.insert("z".to_owned(), json!("x".repeat(40_000)));
    store
}

#[test]
fn a_delete_then_insert_at_key_quota_survives_sorted_reporting() {
    let store = full_key_store();
    let source = AllowedSource::internal_fixture(
        "sdk-swap",
        "ctx.store.delete('z'); ctx.store.set('a', 1); 'ok'",
        1,
    );
    let outcome = invoke(&host(), &source, "{}", &store).unwrap();
    assert_eq!(outcome.outcome, GuestOutcome::Ok);
    assert_eq!(
        outcome.effects.store_changes,
        vec![
            StoreChange {
                key: "a".to_owned(),
                value: Some(json!(1))
            },
            StoreChange {
                key: "z".to_owned(),
                value: None
            }
        ]
    );
    assert_eq!(store.len(), MAX_KEYS_PER_PACKAGE);
    assert!(store.contains_key("z"));
    let reversed = AllowedSource::internal_fixture(
        "sdk-swap",
        "ctx.store.set('a', 1); ctx.store.delete('z'); 'bad'",
        1,
    );
    let rejected = invoke(&host(), &reversed, "{}", &store).unwrap();
    assert_eq!(rejected.outcome, GuestOutcome::SdkError);
    assert_eq!(rejected.detail.as_deref(), Some("quota_keys"));
    assert!(rejected.effects.is_empty());
}

#[test]
fn shrinking_then_growing_at_byte_quota_survives_sorted_reporting() {
    let store = near_byte_limit_store();
    let source = AllowedSource::internal_fixture(
        "sdk-bytes",
        "ctx.store.set('z', 'x'.repeat(20000)); ctx.store.set('a', 'x'.repeat(40000)); 'ok'",
        1,
    );
    let outcome = invoke(&host(), &source, "{}", &store).unwrap();
    assert_eq!(outcome.outcome, GuestOutcome::Ok);
    assert_eq!(outcome.effects.store_changes.len(), 2);
    assert_eq!(
        outcome.effects.store_changes[0].value,
        Some(json!("x".repeat(40000)))
    );
    assert_eq!(
        outcome.effects.store_changes[1].value,
        Some(json!("x".repeat(20000)))
    );
    let reversed = AllowedSource::internal_fixture(
        "sdk-bytes",
        "ctx.store.set('a', 'x'.repeat(40000)); ctx.store.set('z', 'x'.repeat(20000)); 'bad'",
        1,
    );
    let rejected = invoke(&host(), &reversed, "{}", &store).unwrap();
    assert_eq!(rejected.outcome, GuestOutcome::SdkError);
    assert_eq!(rejected.detail.as_deref(), Some("quota_bytes"));
    assert!(rejected.effects.is_empty());
}

#[test]
fn reported_batches_reject_noncanonical_changes_and_invalid_values() {
    let namespace = PluginNamespace::new(&"a".repeat(64), 1).unwrap();
    for changes in [
        vec![("a", Some(json!(1))), ("a", None)],
        vec![("z", None), ("a", Some(json!(1)))],
        vec![("Bad Key", Some(json!(1)))],
        vec![("a", Some(json!(1.5)))],
        vec![("a", Some(json!("x".repeat(MAX_VALUE_BYTES))))],
        vec![("a", Some(json!([[[[[[[[[0]]]]]]]]])))],
    ] {
        let effects = SdkEffects {
            store_changes: changes
                .into_iter()
                .map(|(key, value)| StoreChange {
                    key: key.to_owned(),
                    value,
                })
                .collect(),
            ..SdkEffects::default()
        };
        assert!(
            validate_effects(&effects, &namespace, &BTreeMap::new()).is_err(),
            "{effects:?}"
        );
    }
    let too_many = SdkEffects {
        store_changes: vec![StoreChange {
            key: "a".to_owned(),
            value: Some(json!(1)),
        }],
        ..SdkEffects::default()
    };
    assert_eq!(
        validate_effects(&too_many, &namespace, &full_key_store())
            .unwrap_err()
            .code(),
        "quota_keys"
    );
    let too_large = SdkEffects {
        store_changes: vec![StoreChange {
            key: "a".to_owned(),
            value: Some(json!("x".repeat(40000))),
        }],
        ..SdkEffects::default()
    };
    assert_eq!(
        validate_effects(&too_large, &namespace, &near_byte_limit_store())
            .unwrap_err()
            .code(),
        "quota_bytes"
    );
}
