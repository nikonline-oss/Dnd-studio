//! EV-2.1: the envelope specification and its canonical rule (ADR-0064).
//!
//! The module is pure, so these tests are the executable part of the specification: canonical
//! bytes, the projection comparison that replaces `hash(before) == state_hash`, deletion, arrays,
//! safe integers, path rules, recipient scoping, and fixtures that tie the new shape to events the
//! existing protocol already produces.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;

use dnd_protocol::patch::{
    BeforeCheck, MAX_SAFE_INTEGER, PatchError, PatchKind, TouchedEnvelope, TouchedPatch,
    canonical_value, parse_canonical, parse_envelope,
};
use serde_json::{Value, json};

fn patch(kind: PatchKind, before: &[(&str, Value)], after: &[(&str, Value)]) -> TouchedPatch {
    let map = |pairs: &[(&str, Value)]| {
        pairs
            .iter()
            .map(|(path, value)| ((*path).to_owned(), value.clone()))
            .collect::<BTreeMap<_, _>>()
    };
    TouchedPatch::new(
        "character",
        "01930000-0000-7000-8000-000000000001",
        2,
        kind,
        map(before),
        map(after),
    )
    .unwrap()
}

fn updated(before: &[(&str, Value)], after: &[(&str, Value)]) -> TouchedPatch {
    patch(PatchKind::Updated, before, after)
}

/// A token move, so it can sit next to a character patch in one envelope.
fn moved_token(from: i64, to: i64) -> TouchedPatch {
    TouchedPatch::new(
        "token",
        "01930000-0000-7000-8000-00000000000b",
        1,
        PatchKind::Moved,
        BTreeMap::from([("x".to_owned(), json!(from)), ("y".to_owned(), json!(from))]),
        BTreeMap::from([("x".to_owned(), json!(to)), ("y".to_owned(), json!(to))]),
    )
    .unwrap()
}

/// Builds a patch without validating it, for the cases that must be refused.
fn raw(kind: PatchKind, before: &[(&str, Value)], after: &[(&str, Value)]) -> TouchedPatch {
    let map = |pairs: &[(&str, Value)]| {
        pairs
            .iter()
            .map(|(path, value)| ((*path).to_owned(), value.clone()))
            .collect::<BTreeMap<_, _>>()
    };
    TouchedPatch {
        object: "character".to_owned(),
        id: "01930000-0000-7000-8000-000000000001".to_owned(),
        schema_version: 2,
        kind,
        before: map(before),
        after: map(after),
    }
}

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!(
        "{}/tests/fixtures/envelope/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

#[test]
fn canonical_form_is_sorted_compact_and_stable() {
    let changed = updated(
        &[("hp", json!(15)), ("sheet_json.hp", json!(15))],
        &[("hp", json!(5)), ("sheet_json.hp", json!(5))],
    );
    let canonical = String::from_utf8(changed.canonical().unwrap()).unwrap();
    assert_eq!(
        canonical,
        r#"{"after":{"hp":5,"sheet_json.hp":5},"before":{"hp":15,"sheet_json.hp":15},"id":"01930000-0000-7000-8000-000000000001","kind":"updated","object":"character","schemaVersion":2}"#
    );
    // Same content, inserted in the other order, hashes the same.
    let reordered = updated(
        &[("sheet_json.hp", json!(15)), ("hp", json!(15))],
        &[("sheet_json.hp", json!(5)), ("hp", json!(5))],
    );
    assert_eq!(changed.hash().unwrap(), reordered.hash().unwrap());
    assert_eq!(
        canonical,
        String::from_utf8(reordered.canonical().unwrap()).unwrap()
    );
    assert_eq!(changed.hash().unwrap().to_hex().len(), 64);
}

#[test]
fn nested_object_keys_are_sorted_bytewise_at_every_level() {
    let value = json!({"z": 1, "a": {"β": 2, "b": 3}, "m": [3, 1, 2]});
    let canonical = String::from_utf8(canonical_value(&value).unwrap()).unwrap();
    assert_eq!(canonical, r#"{"a":{"b":3,"β":2},"m":[3,1,2],"z":1}"#);
}

#[test]
fn the_projection_replaces_the_full_state_comparison() {
    let changed = updated(&[("hp", json!(15))], &[("hp", json!(5))]);
    // Current object carries many more fields; only the same projection participates.
    let current = json!({"hp": 15, "name": "Aria", "sheet_json": {"hp": 15}});
    assert_eq!(
        changed.check_before(Some(&current)).unwrap(),
        BeforeCheck::Match
    );

    // Whatever the rest of the state is, a different projected leaf diverges.
    let changed_elsewhere = json!({"hp": 12, "name": "Aria", "sheet_json": {"hp": 15}});
    let check = changed.check_before(Some(&changed_elsewhere)).unwrap();
    match check {
        BeforeCheck::Diverged { expected, actual } => assert_ne!(expected, actual),
        BeforeCheck::Match => panic!("a different hp must diverge"),
    }
}

#[test]
fn a_missing_field_never_matches_and_null_is_an_explicit_value() {
    let changed = updated(&[("hp", json!(15))], &[("hp", Value::Null)]);
    // `hp` is absent from the current object: the projection cannot reproduce `before`.
    let missing = json!({"name": "Aria"});
    assert!(matches!(
        changed.check_before(Some(&missing)).unwrap(),
        BeforeCheck::Diverged { .. }
    ));
    // Explicit null is a value: a patch recorded against null matches an explicit null,
    // while the same patch recorded against 15 does not.
    let null_to_one = updated(&[("hp", Value::Null)], &[("hp", json!(1))]);
    let explicit_null = json!({"hp": null});
    assert_eq!(
        null_to_one.check_before(Some(&explicit_null)).unwrap(),
        BeforeCheck::Match
    );
    assert!(matches!(
        changed.check_before(Some(&explicit_null)).unwrap(),
        BeforeCheck::Diverged { .. }
    ));
    // A patch that names a path cannot be built with an empty `before`; the validator is the
    // mechanism that keeps "absent" out of the hash entirely.
    let with_out = raw(PatchKind::Updated, &[], &[("hp", json!(1))]);
    assert_eq!(with_out.validate(), Err(PatchError::EmptyFields));
}

#[test]
fn absence_of_the_object_matches_only_creation() {
    let created = patch(PatchKind::Created, &[], &[("name", json!("Aria"))]);
    assert_eq!(created.check_before(None).unwrap(), BeforeCheck::Match);
    let changed = updated(&[("hp", json!(15))], &[("hp", json!(5))]);
    assert_eq!(
        changed.check_before(None).unwrap_err(),
        PatchError::NotAnObject
    );
}

#[test]
fn deletion_is_a_kind_not_a_null_marker() {
    let deleted = patch(
        PatchKind::Deleted,
        &[("hp", json!(5)), ("name", json!("Aria"))],
        &[],
    );
    let canonical = String::from_utf8(deleted.canonical().unwrap()).unwrap();
    assert!(canonical.contains(r#""after":{}"#));
    assert!(canonical.contains(r#""kind":"deleted""#));
    // A `null` in `after` means "the value became null", not "the field is gone".
    let nulled = updated(&[("hp", json!(5))], &[("hp", Value::Null)]);
    assert_ne!(deleted.hash().unwrap(), nulled.hash().unwrap());
    // Deleted needs something to delete.
    assert_eq!(
        TouchedPatch::new(
            "character",
            "x",
            2,
            PatchKind::Deleted,
            BTreeMap::new(),
            BTreeMap::new()
        )
        .unwrap_err(),
        PatchError::KindMismatch("deleted needs before set, after empty")
    );
}

#[test]
fn arrays_are_ordered_replacements() {
    let first = updated(
        &[("tags", json!(["a", "b"]))],
        &[("tags", json!(["b", "a"]))],
    );
    let second = updated(
        &[("tags", json!(["a", "b"]))],
        &[("tags", json!(["a", "b"]))],
    );
    assert_ne!(first.hash().unwrap(), second.hash().unwrap());
    // Duplicated entries are meaningful, not collapsed.
    let dupes = updated(&[("tags", json!([]))], &[("tags", json!(["a", "a"]))]);
    let once = updated(&[("tags", json!([]))], &[("tags", json!(["a"]))]);
    assert_ne!(dupes.hash().unwrap(), once.hash().unwrap());
}

#[test]
fn only_javascript_safe_integers_are_canonical() {
    let max = updated(&[("n", json!(0))], &[("n", json!(MAX_SAFE_INTEGER))]);
    assert!(max.canonical().is_ok());
    let min = updated(
        &[("n", json!(0))],
        &[("n", json!(-(MAX_SAFE_INTEGER as i64)))],
    );
    assert!(min.canonical().is_ok());
    let too_big = updated(&[("n", json!(0))], &[("n", json!(MAX_SAFE_INTEGER + 1))]);
    assert_eq!(
        too_big.canonical().unwrap_err(),
        PatchError::IntegerOutOfRange
    );
    let float = updated(&[("n", json!(0))], &[("n", json!(1.5))]);
    assert_eq!(float.canonical().unwrap_err(), PatchError::Float);
}

#[test]
fn field_paths_are_bounded_and_structured() {
    for path in ["", "hp..value", ".hp", "hp.", "hp value", "hp/5"] {
        assert!(
            matches!(
                TouchedPatch::new(
                    "character",
                    "x",
                    1,
                    PatchKind::Updated,
                    BTreeMap::from([(path.to_owned(), json!(1))]),
                    BTreeMap::from([(path.to_owned(), json!(2))]),
                ),
                Err(PatchError::InvalidPath(_))
            ),
            "path `{path}` must be refused"
        );
    }
    let deep = "a.b.c.d.e.f.g.h.i";
    assert!(matches!(
        raw(PatchKind::Updated, &[(deep, json!(1))], &[(deep, json!(2))]).validate(),
        Err(PatchError::InvalidPath(_))
    ));
    // A dotted path reads the nested leaf, not the whole object.
    let nested = updated(
        &[("sheet_json.hp", json!(15))],
        &[("sheet_json.hp", json!(5))],
    );
    let current = json!({"sheet_json": {"hp": 15, "ac": 12}});
    assert_eq!(
        nested.check_before(Some(&current)).unwrap(),
        BeforeCheck::Match
    );
}

#[test]
fn before_and_after_must_name_the_same_paths() {
    assert_eq!(
        raw(
            PatchKind::Updated,
            &[("hp", json!(1))],
            &[("hp", json!(2)), ("ac", json!(3))]
        )
        .validate(),
        Err(PatchError::PathMismatch)
    );
    assert_eq!(
        raw(PatchKind::Updated, &[], &[("hp", json!(2))]).validate(),
        Err(PatchError::EmptyFields)
    );
}

#[test]
fn moved_and_scalar_kinds_are_narrow() {
    let moved = patch(
        PatchKind::Moved,
        &[("x", json!(0)), ("y", json!(0))],
        &[("x", json!(16)), ("y", json!(32))],
    );
    assert!(moved.validate().is_ok());
    let wrong = raw(PatchKind::Moved, &[("x", json!(0))], &[("x", json!(16))]);
    assert!(matches!(wrong.validate(), Err(PatchError::KindMismatch(_))));
    let scalar = patch(
        PatchKind::Scalar,
        &[("clock", json!(1))],
        &[("clock", json!(2))],
    );
    assert!(scalar.validate().is_ok());
    let two = raw(
        PatchKind::Scalar,
        &[("clock", json!(1)), ("day", json!(1))],
        &[("clock", json!(2)), ("day", json!(2))],
    );
    assert!(matches!(two.validate(), Err(PatchError::KindMismatch(_))));
}

#[test]
fn a_recipient_sees_only_visible_fields() {
    let hidden = parse_canonical(&fixture("character-hidden-field.patch.json")).unwrap();
    let visible = hidden
        .retain_visible(|path| path != "secret_notes")
        .expect("the rest stays visible");
    assert_eq!(visible.after.len(), 2);
    assert!(!visible.after.contains_key("secret_notes"));
    assert!(!visible.before.contains_key("secret_notes"));
    let canonical = String::from_utf8(visible.canonical().unwrap()).unwrap();
    assert!(!canonical.contains("lich"));

    let envelope = TouchedEnvelope::new(vec![hidden]).unwrap();
    // A recipient who may see nothing of this object gets no patch at all.
    let nothing = envelope.retain_visible(|_, _, _| false);
    assert!(nothing.touched.is_empty());
    // A recipient who may see the character but not the secret keeps the rest.
    let partial =
        envelope.retain_visible(|object, _, path| object == "character" && path != "secret_notes");
    assert_eq!(partial.touched.len(), 1);
    assert_eq!(partial.touched[0].after.len(), 2);
}

#[test]
fn an_envelope_refuses_empty_and_duplicate_objects() {
    assert_eq!(
        TouchedEnvelope::new(Vec::new()).unwrap_err(),
        PatchError::EmptyFields
    );
    let one = updated(&[("hp", json!(1))], &[("hp", json!(2))]);
    assert_eq!(
        TouchedEnvelope::new(vec![one.clone(), one]).unwrap_err(),
        PatchError::DuplicateObject
    );
    let envelope = TouchedEnvelope::new(vec![
        updated(&[("hp", json!(1))], &[("hp", json!(2))]),
        moved_token(0, 1),
    ])
    .unwrap();
    assert_eq!(envelope.format, 1);
}

#[test]
fn an_envelope_reports_the_first_divergence() {
    let envelope = TouchedEnvelope::new(vec![
        updated(&[("hp", json!(1))], &[("hp", json!(2))]),
        moved_token(0, 1),
    ])
    .unwrap();
    let match_all = envelope
        .check_before(|object, _| match object {
            "character" => Some(json!({"hp": 1})),
            _ => Some(json!({"x": 0, "y": 0})),
        })
        .unwrap();
    assert_eq!(match_all, BeforeCheck::Match);

    let diverged = envelope
        .check_before(|_, _| Some(json!({"hp": 1, "x": 0, "y": 9})))
        .unwrap();
    assert!(matches!(diverged, BeforeCheck::Diverged { .. }));
}

#[test]
fn the_parser_refuses_bytes_it_would_not_produce() {
    let canonical = fixture("character-updated.patch.json");
    let parsed = parse_canonical(&canonical).unwrap();
    assert_eq!(parsed.kind, PatchKind::Updated);

    // Whitespace, unsorted keys or a different member order are not canonical.
    let pretty = serde_json::to_vec_pretty(&parsed).unwrap();
    assert_eq!(
        parse_canonical(&pretty).unwrap_err(),
        PatchError::Unencodable
    );
    let unsorted = String::from(
        r#"{"before":{"hp":15},"after":{"hp":5},"id":"x","kind":"updated","object":"character","schemaVersion":2}"#,
    );
    assert_eq!(
        parse_canonical(unsorted.as_bytes()).unwrap_err(),
        PatchError::Unencodable
    );
}

#[test]
fn fixtures_tie_the_new_shape_to_the_existing_protocol() {
    let legacy = fixture("legacy-character-updated.event.json");
    let event: dnd_protocol::Event = serde_json::from_slice(&legacy).unwrap();
    let dnd_protocol::Event::CharacterUpdated { character } = event else {
        panic!("the fixture is a legacy full-DTO character update");
    };
    // The legacy event still carries the whole object; its patch names only the leaves that move.
    let changed = parse_canonical(&fixture("character-updated.patch.json")).unwrap();
    assert_eq!(changed.id, character.id.to_string());
    assert_eq!(changed.object, "character");
    assert_eq!(changed.schema_version, 2);
    assert_eq!(changed.before.get("hp"), Some(&json!(15)));
    assert_eq!(changed.after.get("hp"), Some(&json!(5)));
    // The legacy event still round-trips unchanged, and it is necessarily larger than the patch:
    // the old form carries the whole DTO, the new one only the leaves that moved.
    let legacy_event = dnd_protocol::Event::CharacterUpdated {
        character: character.clone(),
    };
    let encoded = serde_json::to_vec(&legacy_event).unwrap();
    assert_eq!(
        serde_json::from_slice::<dnd_protocol::Event>(&encoded).unwrap(),
        legacy_event
    );
    assert!(encoded.len() > fixture("character-updated.patch.json").len());

    let deleted = parse_canonical(&fixture("character-deleted.patch.json")).unwrap();
    assert_eq!(deleted.kind, PatchKind::Deleted);
    let moved = parse_canonical(&fixture("token-moved.patch.json")).unwrap();
    assert_eq!(moved.kind, PatchKind::Moved);
    assert_eq!(moved.object, "token");

    // The divergence fixture: the patch expects hp 15, current state says 12.
    let current: Value = serde_json::from_slice(&fixture("character-current.json")).unwrap();
    let changed_elsewhere = parse_canonical(&fixture("character-updated.patch.json")).unwrap();
    assert!(matches!(
        changed_elsewhere.check_before(Some(&current)).unwrap(),
        BeforeCheck::Diverged { .. }
    ));
    // `sheet_json.hp` agrees, but `hp` does not: one diverging leaf is enough.
    let sheet_only = updated(
        &[("sheet_json.hp", json!(12))],
        &[("sheet_json.hp", json!(11))],
    );
    assert_eq!(
        sheet_only.check_before(Some(&current)).unwrap(),
        BeforeCheck::Match
    );
}

#[test]
fn fixture_hashes_are_stable() {
    for name in [
        "character-updated.patch.json",
        "character-deleted.patch.json",
        "token-moved.patch.json",
        "character-hidden-field.patch.json",
    ] {
        let bytes = fixture(name);
        let parsed = parse_canonical(&bytes).expect(name);
        let hash = parsed.hash().unwrap().to_hex();
        assert_eq!(hash.len(), 64, "{name}");
        // Re-encoding reproduces the fixture byte for byte.
        assert_eq!(parsed.canonical().unwrap(), bytes, "{name}");
    }
}

#[test]
fn unknown_fields_and_float_parsing_are_refused_early() {
    // An extra member is rejected by the shape, not accepted and then dropped.
    let extra = String::from(
        r#"{"after":{"hp":5},"before":{"hp":15},"id":"x","kind":"updated","object":"character","schemaVersion":2,"extra":true}"#,
    );
    assert_eq!(
        parse_canonical(extra.as_bytes()).unwrap_err(),
        PatchError::Unencodable
    );
    // `1.0` arrives from JSON as a float and is refused: only integers are canonical.
    let float = String::from(
        r#"{"after":{"hp":5.0},"before":{"hp":15},"id":"x","kind":"updated","object":"character","schemaVersion":2}"#,
    );
    // The specific reason is preserved rather than flattened into "unencodable".
    assert_eq!(
        parse_canonical(float.as_bytes()).unwrap_err(),
        PatchError::Float
    );
    assert_eq!(
        canonical_value(&json!({"hp": 1.0})).unwrap_err(),
        PatchError::Float
    );
}

#[test]
fn nested_hidden_leaves_do_not_slip_through_a_visible_root() {
    // The snapshot policy (ADR-0049) filters nested sheet leaves. A root-only filter would keep
    // `sheet_json.secret_notes` just because the root `sheet_json` is visible.
    let nested = updated(
        &[
            ("sheet_json.hp", json!(15)),
            ("sheet_json.secret_notes", json!("the duke is a lich")),
        ],
        &[
            ("sheet_json.hp", json!(5)),
            ("sheet_json.secret_notes", json!("the duke is a lich")),
        ],
    );
    let visible = nested
        .retain_visible(|path| path != "sheet_json.secret_notes")
        .expect("a visible subset remains");
    assert!(visible.after.contains_key("sheet_json.hp"));
    assert!(!visible.after.contains_key("sheet_json.secret_notes"));
    let canonical = String::from_utf8(visible.canonical().unwrap()).unwrap();
    assert!(!canonical.contains("lich"), "{canonical}");

    // Hiding every field of the patch removes it entirely.
    assert!(nested.retain_visible(|_| false).is_none());
}

#[test]
fn overlapping_paths_are_ambiguous_and_refused() {
    // `sheet_json` as a whole and `sheet_json.hp` would encode the same value two ways.
    let overlapping = raw(
        PatchKind::Updated,
        &[
            ("sheet_json", json!({"hp": 15})),
            ("sheet_json.hp", json!(15)),
        ],
        &[
            ("sheet_json", json!({"hp": 5})),
            ("sheet_json.hp", json!(5)),
        ],
    );
    assert_eq!(overlapping.validate(), Err(PatchError::AmbiguousPaths));
    // Object-valued leaf plus a dotted path into the same object would have two spellings.
    let mixed = raw(
        PatchKind::Updated,
        &[("sheet_json", json!({"hp": 15}))],
        &[("sheet_json.hp", json!(5))],
    );
    assert_eq!(mixed.validate(), Err(PatchError::PathMismatch));
    let same_side = raw(
        PatchKind::Created,
        &[],
        &[("a", json!(1)), ("a.b", json!(2))],
    );
    assert_eq!(same_side.validate(), Err(PatchError::AmbiguousPaths));
}

#[test]
fn hiding_one_coordinate_drops_the_whole_move() {
    let moved = moved_token(0, 16);
    assert!(moved.retain_visible(|_| true).is_some());
    // A recipient who may not see `y` must not receive a half-move that cannot be hashed.
    assert!(moved.retain_visible(|path| path != "y").is_none());
    let envelope = TouchedEnvelope::new(vec![moved]).unwrap();
    assert!(
        envelope
            .retain_visible(|_, _, path| path != "y")
            .touched
            .is_empty()
    );
}

#[test]
fn envelope_parsing_applies_the_envelope_rules() {
    let one = updated(&[("hp", json!(1))], &[("hp", json!(2))]);
    let good = serde_json::to_vec(&TouchedEnvelope::new(vec![one.clone()]).unwrap()).unwrap();
    assert_eq!(parse_envelope(&good).unwrap().touched.len(), 1);

    // Failed format version.
    let wrong_format = String::from_utf8(good.clone())
        .unwrap()
        .replace(r#""format":1"#, r#""format":2"#);
    assert_eq!(
        parse_envelope(wrong_format.as_bytes()).unwrap_err(),
        PatchError::Unencodable
    );

    // Duplicates and an empty list are refused even though serde would accept the shape.
    let duplicates =
        serde_json::to_vec(&json!({"format": 1, "touched": [one.clone(), one]})).unwrap();
    assert_eq!(
        parse_envelope(&duplicates).unwrap_err(),
        PatchError::DuplicateObject
    );
    let empty = serde_json::to_vec(&json!({"format": 1, "touched": []})).unwrap();
    assert_eq!(parse_envelope(&empty).unwrap_err(), PatchError::EmptyFields);
}

#[test]
fn the_wire_dto_needs_a_parsed_sheet_before_leaf_paths_work() {
    // `CharacterDto.sheet_json` is a JSON *string*, not an object. A leaf path such as
    // `sheet_json.hp` therefore cannot be projected from the wire DTO itself: EV-2.2 must parse
    // the sheet first. This test pins the limitation so it cannot be discovered late.
    let character = dnd_protocol::CharacterDto {
        id: dnd_protocol::CharacterId(uuid::Uuid::from_u128(1)),
        kind: dnd_protocol::CharacterKind::Pc,
        name: "Aria".to_owned(),
        owner: None,
        status: dnd_protocol::CharacterStatus::Active,
        sheet_json: r#"{"hp":15}"#.to_owned(),
        conditions: Vec::new(),
        version: dnd_protocol::Version::INITIAL,
    };
    let wire = serde_json::to_value(&character).unwrap();
    assert!(wire.get("sheet_json").unwrap().is_string());

    let leaf = updated(
        &[("sheet_json.hp", json!(15))],
        &[("sheet_json.hp", json!(5))],
    );
    assert!(matches!(
        leaf.check_before(Some(&wire)).unwrap(),
        BeforeCheck::Diverged { .. }
    ));

    // Once the sheet is parsed into the object the caller projects against, the leaf works.
    let mut parsed = wire;
    parsed["sheet_json"] = serde_json::from_str(&character.sheet_json).unwrap();
    assert_eq!(
        leaf.check_before(Some(&parsed)).unwrap(),
        BeforeCheck::Match
    );
}
