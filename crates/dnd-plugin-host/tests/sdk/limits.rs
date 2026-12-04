//! Resource limits exercised through the existing real-helper harness.
use super::*;
use dnd_plugin_host::sdk::{SdkState, validate_effects_budget};
use dnd_plugin_host::{PluginNamespace, SdkEffects, StoreChange};
use std::time::Duration;

fn state(count: usize, bytes: usize) -> SdkState {
    SdkState::new(
        PluginNamespace::new(&"a".repeat(64), 1).unwrap(),
        BTreeMap::new(),
        8,
        Duration::from_secs(30),
        count,
        bytes,
    )
}

fn code(answer: &str) -> Value {
    serde_json::from_str(answer).unwrap()
}

#[test]
fn exact_wire_byte_budget_accepts_null_unicode_and_escaping_but_refuses_one_less() {
    for value in [Value::Null, json!("é\n\"\\😀"), json!({"nested":[1,true]})] {
        let change = StoreChange {
            key: "value".to_owned(),
            value: Some(value.clone()),
        };
        let bytes = serde_json::to_vec(&change).unwrap().len();
        let mut exact = state(1, bytes);
        assert_eq!(
            code(&exact.dispatch("store.set", "value", &value.to_string()))["ok"],
            true
        );
        assert_eq!(exact.into_effects().store_changes, vec![change]);
        let mut short = state(1, bytes - 1);
        assert_eq!(
            code(&short.dispatch("store.set", "value", &value.to_string()))["code"],
            "effects_limit"
        );
        assert!(short.into_effects().is_empty());
    }
}

#[test]
fn mixed_mutators_share_one_count_and_reads_do_not_spend_it() {
    let mut state = state(4, 4096);
    for (op, key, value) in [
        ("store.set", "x", "1"),
        ("cache.set", "hint", "2"),
        ("journal.record", "event", "{}"),
        ("store.delete", "missing", ""),
    ] {
        assert_eq!(code(&state.dispatch(op, key, value))["ok"], true);
    }
    for _ in 0..10 {
        assert_eq!(code(&state.dispatch("store.get", "x", ""))["value"], 1);
    }
    assert_eq!(state.effects().store_changes.len(), 2);
    assert_eq!(
        code(&state.dispatch("store.set", "x", "2"))["code"],
        "effects_limit"
    );
    assert_eq!(
        code(&state.dispatch("sdk.reject", "key_invalid", ""))["code"],
        "effects_limit"
    );
    assert!(state.effects().is_empty());
    assert!(state.into_effects().is_empty());
}

#[test]
fn cumulative_bytes_include_repeated_cache_and_namespaced_journal_objects() {
    let mut sample = state(3, 4096);
    sample.dispatch("cache.set", "hint", "1");
    sample.dispatch("journal.record", "event", "{}");
    let effects = sample.effects();
    let bytes = serde_json::to_vec(&effects.cache_writes[0]).unwrap().len()
        + serde_json::to_vec(&effects.journal_records[0])
            .unwrap()
            .len();
    let mut exact = state(3, bytes);
    assert_eq!(code(&exact.dispatch("cache.set", "hint", "1"))["ok"], true);
    assert_eq!(
        code(&exact.dispatch("journal.record", "event", "{}"))["ok"],
        true
    );
    assert_eq!(
        code(&exact.dispatch("cache.set", "hint", "1"))["code"],
        "effects_limit"
    );
    assert!(exact.effects().is_empty());
}

#[test]
fn oversized_raw_json_is_refused_before_parsing_and_zero_limits_start_poisoned() {
    let mut state = state(2, 64);
    let malformed = "[".repeat(65);
    assert_eq!(
        code(&state.dispatch("store.set", "x", &malformed))["code"],
        "effects_limit"
    );
    assert!(state.effects().is_empty());
    for (count, bytes) in [(0, 64), (1, 0)] {
        let state = super::limits::state(count, bytes);
        assert_eq!(state.poisoned(), Some("effects_limit"));
    }
}

#[test]
fn host_rechecks_final_batch_count_and_exact_wire_bytes() {
    let effects = SdkEffects {
        store_changes: vec![StoreChange {
            key: "a".to_owned(),
            value: Some(Value::Null),
        }],
        ..SdkEffects::default()
    };
    let bytes = serde_json::to_vec(&effects.store_changes[0]).unwrap().len();
    assert!(validate_effects_budget(&effects, 1, bytes).is_ok());
    for (count, limit) in [(0, bytes), (1, bytes - 1)] {
        assert_eq!(
            validate_effects_budget(&effects, count, limit)
                .unwrap_err()
                .code(),
            "effects_limit"
        );
    }
}

#[test]
fn effect_budgets_are_mandatory_positive_policy_fields() {
    for (count, bytes) in [
        (None, Some(1024)),
        (Some(1), None),
        (Some(0), Some(1024)),
        (Some(1), Some(0)),
    ] {
        let mut p = policy();
        p.effect_count = count;
        p.effect_bytes = bytes;
        assert!(matches!(
            Host::new(p, helper()),
            Err(HostError::InvalidPolicy(_))
        ));
    }
}

#[test]
fn caught_effect_overflow_and_get_conversion_keep_the_first_refusal() {
    let mut p = policy();
    p.effect_count = Some(1);
    let host = Host::new(p, helper()).unwrap();
    let outcome = run(
        &host,
        "ctx.store.set('a',1); try{ctx.cache.set('h',1);}catch(e){} try{ctx.store.set('Bad Key',1);}catch(e){} 'ok'",
    );
    assert_eq!(outcome.outcome, GuestOutcome::SdkError);
    assert_eq!(outcome.detail.as_deref(), Some("effects_limit"));
    assert!(outcome.effects.is_empty());
}

#[test]
fn raw_payload_overflow_poison_is_recorded_before_bridge_conversion_or_parse() {
    for source in [
        "try{ctx.store.set('x','x'.repeat(1000));}catch(e){} 'ok'",
        "ctx.store.set('a',1);try{ctx.cache.set('h','x'.repeat(1000));}catch(e){} 'ok'",
    ] {
        let mut p = policy();
        p.effect_bytes = Some(128);
        let outcome = run(&Host::new(p, helper()).unwrap(), source);
        assert_eq!(outcome.outcome, GuestOutcome::SdkError);
        assert_eq!(outcome.detail.as_deref(), Some("effects_limit"));
        assert!(outcome.effects.is_empty());
    }
}

#[test]
fn the_largest_valid_store_value_can_be_read_through_the_bounded_reply() {
    let outcome = run(
        &host(),
        "const x='x'.repeat(65534);ctx.store.set('x',x);String(ctx.store.get('x').length)",
    );
    // The full effects exceed this harness's report cap, while the read itself succeeds.
    assert_eq!(outcome.outcome, GuestOutcome::OutputLimit);
    let mut p = policy();
    p.result_bytes = Some(128 * 1024);
    let outcome = run(
        &Host::new(p, helper()).unwrap(),
        "ctx.store.set('x','x'.repeat(65534));String(ctx.store.get('x').length)",
    );
    assert_eq!(outcome.outcome, GuestOutcome::Ok);
    assert_eq!(value(&outcome), "65534");
}

#[test]
fn caught_unpaired_surrogates_cannot_preserve_staged_effects() {
    for call in [
        r"ctx.store.set('\ud800', 2)",
        r"ctx.cache.get('\ud800')",
        r"ctx.journal.record('\ud800', {})",
    ] {
        let source = format!("ctx.store.set('before', 1); try {{ {call}; }} catch (e) {{}} 'ok'");
        let outcome = run(&host(), &source);
        assert_eq!(outcome.outcome, GuestOutcome::SdkError, "{call}");
        let expected = if call.contains("journal") {
            "journal_type_invalid"
        } else {
            "key_invalid"
        };
        assert_eq!(outcome.detail.as_deref(), Some(expected));
        assert!(outcome.effects.is_empty());
    }
}

#[test]
fn every_mutating_call_is_bounded_even_when_the_final_overlay_stays_small() {
    for call in [
        "ctx.store.set('same', 1)",
        "ctx.store.delete('absent' + i)",
        "ctx.cache.set('same', 1)",
        "ctx.journal.record('same', {})",
    ] {
        let mut policy = policy();
        policy.guest_wall_ms = Some(2_000);
        policy.parent_deadline_ms = Some(4_000);
        let host = Host::new(policy, helper()).unwrap();
        let source =
            format!("try {{ for (let i=0; i<4097; i++) {{ {call}; }} }} catch (e) {{}} 'ok'");
        let outcome = run(&host, &source);
        assert_eq!(outcome.outcome, GuestOutcome::SdkError, "{call}");
        assert_eq!(outcome.detail.as_deref(), Some("effects_limit"));
        assert!(outcome.effects.is_empty());
    }
}

#[test]
fn a_caught_oversized_committed_read_discards_prior_writes() {
    let rows = BTreeMap::from([("large".to_owned(), json!("x".repeat(70_000)))]);
    let source = AllowedSource::internal_fixture(
        "sdk-read-cap",
        "ctx.store.set('before', 1); try { ctx.store.get('large'); } catch(e) {} 'ok'",
        1,
    );
    let outcome = invoke(&host(), &source, "{}", &rows).unwrap();
    assert_eq!(outcome.outcome, GuestOutcome::SdkError);
    assert_eq!(outcome.detail.as_deref(), Some("value_too_large"));
    assert!(outcome.effects.is_empty());
}
