//! Recorded before decomposing mechanics.rs; protects event payload/order, state and RNG use.

use super::*;
use dnd_game_core::{GameRng, apply_traced, evolve_all};
use serde_json::{Value, json};

fn record(state: &mut GameState, intent: Intent, rng: &mut CountingRng) -> Value {
    let (events, trace) =
        apply_traced(state, &envelope(intent, None), &actor(Role::Gm), rng).unwrap();
    evolve_all(state, &events);
    json!({
        "events": events,
        "stages": trace.stages.iter().map(|s| json!([s.stage, s.events])).collect::<Vec<_>>(),
        "rounds": trace.rounds,
        "limit_reached": trace.limit_reached,
        "rng_calls": rng.calls,
    })
}

fn cast() -> Intent {
    Intent::ExecutePluginAction {
        source: tid(0),
        action: "fireball".into(),
        target: None,
        x: 2240,
        y: 1120,
    }
}

fn finish(state: GameState, batches: Vec<Value>, rng: &mut CountingRng) -> Value {
    json!({
        "batches": batches,
        "characters": state.characters,
        "tokens": state.tokens,
        "runtime": state.plugin_runtime,
        "effects": state.effects,
        "rng_calls": rng.calls,
        "next_random": rng.next_u64().to_string(),
    })
}

fn ordinary() -> Value {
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
    action.attack_dice = Some("2d20kh1".into());
    action.damage_dice = "1d6 + 2".into();
    action.critical_if = Some("@natural == 20".into());
    action.critical_dice = Some("1d6".into());
    let mut rng = CountingRng::new(0xAC710);
    let batch = record(
        &mut state,
        Intent::ExecutePluginAction {
            source: tid(0),
            action: "melee_attack".into(),
            target: Some(tid(1)),
            x: 0,
            y: 0,
        },
        &mut rng,
    );
    finish(state, vec![batch], &mut rng)
}

fn movement() -> Value {
    let mut state = world();
    let mut rng = CountingRng::new(0xE817);
    let first = record(
        &mut state,
        Intent::MoveToken {
            id: tid(1),
            x: 10_000,
            y: 1120,
        },
        &mut rng,
    );
    state = GameState::from_snapshot(state.to_snapshot(Seq(0)));
    let pending = &state.plugin_runtime.movements[0];
    let answer = Intent::ResolvePluginReaction {
        movement: pending.id,
        source: pending.offers[0].source,
        accept: true,
    };
    let second = record(&mut state, answer, &mut rng);
    finish(state, vec![first, second], &mut rng)
}

fn resumed() -> Value {
    let mut state = interruption_world("1");
    let mut rng = CountingRng::new(0xDEFE22ED);
    let first = record(&mut state, cast(), &mut rng);
    state = GameState::from_snapshot(state.to_snapshot(Seq(0)));
    let stack = &state.plugin_runtime.action_stacks[0];
    let frame = stack.frames.last().unwrap();
    let answer = Intent::ResolveActionReaction {
        stack: stack.id,
        frame: frame.id,
        source: frame.offers[0].source,
        accept: false,
    };
    let second = record(&mut state, answer, &mut rng);
    finish(state, vec![first, second], &mut rng)
}

fn damage() -> Value {
    let mut state = world();
    prepare_damage(&mut state, true);
    edit_sheet(&mut state, 0, |v| {
        v["defenses"]["immunity"]["fire"] = true.into();
    });
    edit_sheet(&mut state, 1, |v| {
        v["defenses"]["resistance"]["fire"] = true.into();
        v["defenses"]["vulnerability"]["fire"] = true.into();
        v["hp"]["temporary"] = 3.into();
    });
    let mut rng = CountingRng::new(0xDA6A6E);
    let batch = record(&mut state, cast(), &mut rng);
    finish(state, vec![batch], &mut rng)
}

#[test]
fn recorded_action_movement_resume_damage_events_and_rng_are_preserved() {
    let actual = json!({ "ordinary": ordinary(), "movement": movement(), "resumed": resumed(), "damage": damage() });
    let expected: Value = serde_json::from_str(include_str!("baseline.json.snap")).unwrap();
    assert_eq!(actual, expected);
}
