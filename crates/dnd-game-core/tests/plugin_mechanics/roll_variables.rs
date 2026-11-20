//! Attack and save predicates observe the same roll variables through the public intent path.

use super::*;

#[test]
fn attack_predicates_use_total_and_first_kept_natural_but_literals_have_no_natural() {
    for (dice, hit, expected_hp) in [
        ("5 + 2d1kh1 + 1d6", "@natural == 1 && @total >= 7", 97),
        ("20", "@total == 20", 97),
        ("20", "@natural >= 0", 100),
    ] {
        let mut state = world();
        let action = state
            .plugins
            .get_mut("srd5")
            .unwrap()
            .system
            .as_mut()
            .unwrap()
            .mechanics
            .actions
            .iter_mut()
            .find(|a| a.id == "melee_attack")
            .unwrap();
        action.attack_dice = Some(dice.into());
        action.hit = Some(hit.into());
        run(
            &mut state,
            Role::Player,
            Intent::ExecutePluginAction {
                source: tid(0),
                action: "melee_attack".into(),
                target: Some(tid(1)),
                x: 0,
                y: 0,
            },
            None,
        )
        .unwrap();
        assert_eq!(hp(&state, 1), expected_hp, "{dice}: {hit}");
    }
}

#[test]
fn save_predicates_combine_roll_variables_with_the_sources_difficulty_per_target() {
    let mut state = world();
    prepare_damage(&mut state, true);
    let action = state
        .plugins
        .get_mut("srd5")
        .unwrap()
        .system
        .as_mut()
        .unwrap()
        .mechanics
        .actions
        .iter_mut()
        .find(|a| a.id == "fireball")
        .unwrap();
    action.save_dice = Some("7 + 2d1kh1".into());
    action.hit = Some("@total == 8 && @natural == 1 && @difficulty == 10".into());
    cast_fire(&mut state).unwrap();
    assert_eq!(hp(&state, 0), 95);
    assert_eq!(hp(&state, 1), 95);
}
