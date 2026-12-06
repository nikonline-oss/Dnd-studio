//! EV-2.6 corpus: version taxonomy and safe upcasters, checked as a written scenario table.
//!
//! Each case is one property a reviewer can check against [ADR-0069]: only contiguous steps run,
//! add requires a canonical default, remove is refused unless the field is absent/empty and
//! unguarded, gaps and future versions fail closed, and a conversion never returns a partially
//! converted payload.
//!
//! [ADR-0069]: ../../../docs/adr/0069-versioning-and-upcasters.md

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;

use dnd_protocol::versioning::{
    MAX_UPCAST_STEPS, RemoveGuard, SchemaVersion, UpcastError, UpcastRegistry, UpcastRequest,
    UpcastRule, VersionKind, upcast,
};
use proptest::prelude::*;
use serde_json::{Map, Value, json};

const SHA: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const OTHER_SHA: &str = "2222222222222222222222222222222222222222222222222222222222222222";

fn version(value: u32) -> SchemaVersion {
    SchemaVersion::new(value).unwrap()
}

fn map(value: Value) -> Map<String, Value> {
    value.as_object().unwrap().clone()
}

fn registry_with(rules: Vec<UpcastRule>) -> UpcastRegistry {
    let mut registry = UpcastRegistry::new();
    for rule in rules {
        registry
            .insert(rule)
            .expect("the fixture rule must be valid");
    }
    registry
}

fn convert(
    registry: &UpcastRegistry,
    kind: &str,
    from: u32,
    payload: Value,
) -> Result<dnd_protocol::versioning::UpcastOutcome, UpcastError> {
    let payload = map(payload);
    upcast(
        registry,
        &UpcastRequest {
            kind,
            from: version(from),
            content_sha256: None,
            payload: &payload,
        },
    )
}

fn item_v1_to_v2() -> UpcastRule {
    UpcastRule::next("item", version(1))
        .add_field("weight", json!(0))
        .remove_field("legacy_note", RemoveGuard::EmptyOrAbsent)
}

#[test]
fn item_v1_to_v2_adds_a_default_and_drops_only_an_empty_field() {
    let registry = registry_with(vec![item_v1_to_v2()]);
    let outcome = convert(
        &registry,
        "item",
        1,
        json!({"name": "Rope", "legacy_note": "", "nested": {"keep": [3, 1, 2]}}),
    )
    .unwrap();
    assert_eq!(outcome.version, version(2));
    assert_eq!(outcome.payload["weight"], json!(0));
    assert_eq!(outcome.payload["name"], json!("Rope"));
    assert!(!outcome.payload.contains_key("legacy_note"));
    // Untouched fields, including array order, are exactly as stored.
    assert_eq!(outcome.payload["nested"], json!({"keep": [3, 1, 2]}));
    assert_eq!(outcome.plan.from, version(1));
    assert_eq!(outcome.plan.to, version(2));
    assert_eq!(outcome.plan.steps.len(), 1);
    assert_eq!(outcome.plan.steps[0].changed, ["weight", "legacy_note"]);
    assert!(outcome.plan.warnings.is_empty());
}

#[test]
fn an_existing_field_is_never_overwritten_and_a_missing_one_is_a_warning() {
    let registry = registry_with(vec![
        UpcastRule::next("item", version(1))
            .add_field("weight", json!(0))
            .remove_field("legacy_note", RemoveGuard::EmptyOrAbsent),
    ]);
    let outcome = convert(&registry, "item", 1, json!({"weight": 5})).unwrap();
    assert_eq!(outcome.payload["weight"], json!(5));
    let codes: Vec<&str> = outcome
        .plan
        .warnings
        .iter()
        .map(|warning| warning.code)
        .collect();
    assert_eq!(codes, ["field_already_present", "field_already_absent"]);
}

#[test]
fn a_required_field_without_a_default_is_refused() {
    let mut registry = UpcastRegistry::new();
    let refused = registry.insert(UpcastRule::next("item", version(1)).require_field("weight"));
    assert_eq!(refused.unwrap_err().code(), "missing_default");
    assert!(registry.is_empty());
}

#[test]
fn a_removed_field_that_still_holds_data_is_refused() {
    let registry = registry_with(vec![item_v1_to_v2()]);
    for value in [
        json!("note"),
        json!(0),
        json!(false),
        json!([1]),
        json!({"a": 1}),
    ] {
        let refused = convert(&registry, "item", 1, json!({"legacy_note": value})).unwrap_err();
        assert_eq!(refused.code(), "remove_non_empty");
    }
}

#[test]
fn a_removed_reference_is_refused_even_when_null() {
    for guard in [
        RemoveGuard::Referenced,
        RemoveGuard::RequiredByMechanics,
        RemoveGuard::RequiredByVisibility,
        RemoveGuard::RequiredByFormBinding,
    ] {
        let registry = registry_with(vec![
            UpcastRule::next("item", version(1)).remove_field("owner_id", guard),
        ]);
        let refused = convert(&registry, "item", 1, json!({"owner_id": null})).unwrap_err();
        assert_eq!(refused.code(), guard.code(), "{guard:?}");
    }
}

#[test]
fn a_future_version_and_an_unknown_kind_fail_closed() {
    let registry = registry_with(vec![item_v1_to_v2()]);
    assert_eq!(
        convert(&registry, "item", 7, json!({})).unwrap_err().code(),
        "future_version"
    );
    assert_eq!(
        convert(&registry, "form", 1, json!({})).unwrap_err().code(),
        "unknown_kind"
    );
}

#[test]
fn an_already_current_payload_is_a_no_op() {
    let registry = registry_with(vec![item_v1_to_v2()]);
    let outcome = convert(&registry, "item", 2, json!({"weight": 3})).unwrap();
    assert!(outcome.plan.steps.is_empty());
    assert!(outcome.plan.warnings.is_empty());
    assert_eq!(outcome.payload["weight"], json!(3));
}

#[test]
fn a_gap_in_the_chain_is_not_skipped() {
    let registry = registry_with(vec![
        UpcastRule::next("item", version(1)).add_field("a", json!(1)),
        UpcastRule::next("item", version(3)).add_field("b", json!(2)),
    ]);
    assert_eq!(registry.current("item"), Some(version(4)));
    let refused = convert(&registry, "item", 1, json!({})).unwrap_err();
    assert_eq!(refused.code(), "missing_rule");
    // From 3 the known part of the chain still works.
    let outcome = convert(&registry, "item", 3, json!({})).unwrap();
    assert_eq!(outcome.payload["b"], json!(2));
}

#[test]
fn rules_must_be_unique_and_use_a_valid_kind() {
    let mut registry = UpcastRegistry::new();
    registry
        .insert(UpcastRule::next("item", version(1)))
        .unwrap();
    let duplicate = registry.insert(UpcastRule::next("item", version(1)));
    assert_eq!(duplicate.unwrap_err().code(), "duplicate_rule");

    let wrong_kind = registry.insert(UpcastRule::next("Item!", version(1)));
    assert_eq!(wrong_kind.unwrap_err().code(), "invalid_kind");
}

#[test]
fn rule_changes_must_be_unambiguous() {
    let mut registry = UpcastRegistry::new();
    let duplicated = UpcastRule::next("item", version(1))
        .add_field("a", json!(1))
        .add_field("a", json!(2));
    assert_eq!(
        registry.insert(duplicated).unwrap_err().code(),
        "duplicate_path"
    );

    let overlapping = UpcastRule::next("item", version(1))
        .add_field("a", json!(1))
        .add_field("a.b", json!(2));
    assert_eq!(
        registry.insert(overlapping).unwrap_err().code(),
        "ambiguous_paths"
    );

    let bad_path = UpcastRule::next("item", version(1)).add_field("Bad Path", json!(1));
    assert_eq!(
        registry.insert(bad_path).unwrap_err().code(),
        "invalid_path"
    );

    let float = UpcastRule::next("item", version(1)).add_field("a", json!(2.5));
    assert_eq!(
        registry.insert(float).unwrap_err().code(),
        "non_canonical_default"
    );
}

#[test]
fn a_parent_that_is_not_an_object_is_refused_instead_of_replaced() {
    let registry = registry_with(vec![
        UpcastRule::next("item", version(1)).add_field("sheet.weight", json!(0)),
    ]);
    let refused = convert(&registry, "item", 1, json!({"sheet": 3})).unwrap_err();
    assert_eq!(refused.code(), "path_conflict");
}

#[test]
fn a_zero_version_is_refused_before_anything_else() {
    assert_eq!(SchemaVersion::new(0).unwrap_err().code(), "zero_version");
}

#[test]
fn a_pinned_rule_requires_and_checks_the_package_content_hash() {
    let rule = UpcastRule::next("item", version(1))
        .pinned_to_content(SHA)
        .add_field("weight", json!(0));
    let registry = registry_with(vec![rule]);
    let payload = map(json!({"name": "Rope"}));

    let missing = upcast(
        &registry,
        &UpcastRequest {
            kind: "item",
            from: version(1),
            content_sha256: None,
            payload: &payload,
        },
    )
    .unwrap_err();
    assert_eq!(missing.code(), "content_hash_required");

    let wrong = upcast(
        &registry,
        &UpcastRequest {
            kind: "item",
            from: version(1),
            content_sha256: Some(OTHER_SHA),
            payload: &payload,
        },
    )
    .unwrap_err();
    assert_eq!(wrong.code(), "content_hash_mismatch");

    let matching = upcast(
        &registry,
        &UpcastRequest {
            kind: "item",
            from: version(1),
            content_sha256: Some(SHA),
            payload: &payload,
        },
    )
    .unwrap();
    assert_eq!(matching.payload["weight"], json!(0));
}

#[test]
fn a_non_canonical_payload_is_refused_not_silently_kept() {
    let registry = registry_with(vec![UpcastRule::next("item", version(1))]);
    let refused = convert(&registry, "item", 1, json!({"weight": 1.5})).unwrap_err();
    assert_eq!(refused.code(), "non_canonical_payload");
}

#[test]
fn a_chain_longer_than_the_step_budget_is_refused() {
    let rules = (1..=(MAX_UPCAST_STEPS as u32) + 1)
        .map(|from| UpcastRule::next("item", version(from)).add_field("x", json!(1)))
        .collect();
    let registry = registry_with(rules);
    let refused = convert(&registry, "item", 1, json!({})).unwrap_err();
    assert_eq!(refused.code(), "too_many_steps");
}

#[test]
fn version_kinds_have_distinct_codes_and_named_owners() {
    let kinds = [
        VersionKind::Plugin,
        VersionKind::Api,
        VersionKind::ObjectSchema,
        VersionKind::Protocol,
        VersionKind::Storage,
        VersionKind::SavedRuntime,
    ];
    let codes: BTreeMap<&str, &str> = kinds
        .iter()
        .map(|kind| (kind.code(), kind.owner()))
        .collect();
    assert_eq!(codes.len(), kinds.len());
    assert!(codes.values().all(|owner| !owner.is_empty()));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// The same payload and registry always produce the same outcome, and a rule never touches
    /// fields it does not name.
    #[test]
    fn upcasting_is_deterministic_and_leaves_unnamed_fields_alone(
        entries in prop::collection::btree_map(
            prop::sample::select(vec!["name", "weight", "tags", "legacy_note"]),
            prop_oneof![
                Just(json!(null)),
                // JavaScript-safe integers only: the corpus must exercise conversion, not the
                // canonical encoder's own range refusal.
                (-9_007_199_254_740_991_i64..=9_007_199_254_740_991_i64)
                    .prop_map(|value| json!(value)),
                Just(json!("")),
                Just(json!([])),
            ],
            0..4,
        ),
    ) {
        let registry = registry_with(vec![item_v1_to_v2()]);
        let payload: Map<String, Value> = entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect();
        let request = UpcastRequest {
            kind: "item",
            from: version(1),
            content_sha256: None,
            payload: &payload,
        };
        // A refusal is a valid outcome; what must never differ is the result of identical runs.
        match (upcast(&registry, &request), upcast(&registry, &request)) {
            (Ok(first), Ok(second)) => {
                prop_assert_eq!(&first.payload, &second.payload);
                prop_assert_eq!(&first.plan, &second.plan);
                for (key, value) in &payload {
                    if key == "legacy_note" {
                        continue;
                    }
                    prop_assert_eq!(first.payload.get(key), Some(value));
                }
                prop_assert_eq!(first.version, version(2));
            }
            (Err(first), Err(second)) => prop_assert_eq!(first.code(), second.code()),
            _ => prop_assert!(false, "identical runs produced different outcomes"),
        }
    }
}
