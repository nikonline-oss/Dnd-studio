//! The contexts share evaluation, not their namespace or empty-condition policy.
use super::*;
use dnd_protocol::{CharacterId, CharacterKind, CharacterStatus, Version};

fn character() -> CharacterDto {
    CharacterDto {
        id: CharacterId::new_v7(),
        kind: CharacterKind::Pc,
        name: "A".into(),
        owner: None,
        status: CharacterStatus::Active,
        sheet_json: r#"{"bonus":2,"flag":true}"#.into(),
        conditions: Vec::new(),
        version: Version::INITIAL,
    }
}

#[test]
fn character_predicates_and_raw_evaluation_keep_distinct_blank_policies() {
    let state = GameState::new("Test");
    let vars = BTreeMap::new();
    let scope = Scope::new(&state, None, &vars);
    for source in ["", " ", "\t"] {
        assert!(!expression_holds(&scope, source));
        assert!(predicate(&state, None, &vars, source));
    }
}

#[test]
fn truth_conversion_and_unknown_fields_do_not_depend_on_a_trigger() {
    let state = GameState::new("Test");
    let vars = BTreeMap::from([("total".into(), 7)]);
    for source in ["true", "1", "-2", "@total == 7"] {
        assert!(predicate(&state, None, &vars, source), "{source}");
    }
    for source in ["false", "0", "@unknown", "1 / 0", "("] {
        assert!(!predicate(&state, None, &vars, source), "{source}");
    }
}

#[test]
fn variables_override_sheet_fields_in_predicates_and_dice() {
    let state = GameState::new("Test");
    let character = character();
    let vars = BTreeMap::from([("bonus".into(), 7)]);
    assert!(expr_holds(
        &state,
        &character,
        &vars,
        "@bonus == 7 && @flag"
    ));
    assert!(expr_holds(
        &state,
        &character,
        &BTreeMap::new(),
        "@bonus == 2"
    ));
    let mut rng = crate::SplitMix64::new(1);
    assert_eq!(
        roll_dice(&state, "1d1 + @bonus", Some(&character), &vars, &mut rng).map(|roll| roll.total),
        Some(8)
    );
    assert!(roll_dice(&state, "1d1 + @flag", Some(&character), &vars, &mut rng).is_none());
}

#[test]
fn variables_cannot_forge_known_conditions_in_a_character_predicate() {
    let state = GameState::new("Test");
    let vars = BTreeMap::from([("condition.unknown".into(), 1)]);
    assert!(!predicate(&state, None, &vars, "@condition.unknown"));
}
