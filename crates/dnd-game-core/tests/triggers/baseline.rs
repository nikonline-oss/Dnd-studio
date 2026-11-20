//! Recorded on the original implementation before separating the trigger modules.
//! Protects event order/payloads, continuation state and the RNG stream across that boundary.

use super::*;
use dnd_game_core::{Actor, GameRng, apply_traced, evolve_all};
use serde_json::{Value, json};

fn record(
    state: &mut GameState,
    role: Role,
    intent: Intent,
    version: Option<Version>,
    rng: &mut CountingRng,
) -> Value {
    match apply_traced(state, &envelope(intent, version), &actor(role), rng) {
        Ok((events, trace)) => {
            evolve_all(state, &events);
            json!({
                "events": events,
                "rounds": trace.rounds,
                "limit_reached": trace.limit_reached,
                "stages": trace.stages.iter().map(|stage| json!([stage.stage, stage.events])).collect::<Vec<_>>(),
                "rng_calls": rng.calls,
            })
        }
        Err(reason) => json!({ "rejected": reason, "rng_calls": rng.calls }),
    }
}

fn scenario(manual: bool) -> Value {
    let mut state = world();
    let steps = if manual {
        let mut last = reveal_secret();
        last.when = Some("@roll.count == 2 && @roll.delta < 0".into());
        let mut damage = manual_damage_step();
        if let TriggerAction::ChangeResource { dice, .. } = &mut damage.action {
            *dice = "1d4".into();
        }
        vec![damage, last]
    } else {
        vec![
            step(TriggerAction::Roll {
                dice: "1d6 + @str_mod".into(),
                label: "First roll".into(),
            }),
            step(TriggerAction::ChangeResource {
                resource: "hp".into(),
                dice: "1d4 + @roll".into(),
                heal: false,
                target: ResourceTarget::Map,
                attack: None,
                manual: false,
            }),
            step(TriggerAction::AddCondition {
                condition: "poisoned".into(),
            }),
            step(TriggerAction::GiveItem {
                name: "Talisman".into(),
            }),
            step(TriggerAction::SpawnTokens {
                character: pooled_character_id(0),
                count: 2,
                placement: SpawnPlacement::Zone {
                    id: ZoneId(v7(ZONE)),
                },
            }),
            step(TriggerAction::ApplyEffect {
                label: "Visible magic".into(),
                condition: None,
                resource: None,
                dice: None,
                heal: false,
                reveal: vec![TokenField::Effects],
                duration: EffectDurationDef::Rounds { rounds: 3 },
            }),
            step(TriggerAction::StartCombat),
            reveal_secret(),
        ]
    };
    let mut definition = manual_scoped(steps);
    definition.once = true;
    create(&mut state, 90, definition);
    let fire = || Intent::FireTrigger {
        id: trigger(90),
        token: Some(pooled_token_id(0)),
    };
    let mut rng = CountingRng::new(0xA11CE);
    let mut batches = vec![
        record(&mut state, Role::Player, fire(), None, &mut rng),
        record(&mut state, Role::Gm, fire(), None, &mut rng),
    ];
    if manual {
        // The same saved process must resume after a reload, with each actual owner rolling.
        state = GameState::from_snapshot(state.to_snapshot(Seq(0)));
        let requests: Vec<_> = state.roll_requests.values().cloned().collect();
        for request in requests {
            let actor = Actor {
                user_id: state.characters[&request.character].owner.unwrap(),
                role: Role::Player,
            };
            let (events, trace) = apply_traced(
                &state,
                &envelope(
                    Intent::FulfillRollRequest { id: request.id },
                    Some(request.version),
                ),
                &actor,
                &mut rng,
            )
            .unwrap();
            evolve_all(&mut state, &events);
            batches
                .push(json!({ "events": events, "rounds": trace.rounds, "rng_calls": rng.calls }));
        }
    }
    batches.push(record(&mut state, Role::Gm, fire(), None, &mut rng));
    let calls = rng.calls;
    json!({
        "batches": batches,
        "characters": state.characters,
        "runtime": state.plugin_runtime,
        "roll_requests": state.roll_requests,
        "rng_calls": calls,
        "next_random": rng.next_u64().to_string(),
    })
}

#[test]
fn recorded_trigger_events_continuations_and_rng_are_preserved() {
    let actual = json!({ "scene": scenario(false), "manual": scenario(true) });
    let expected: Value = serde_json::from_str(include_str!("baseline.json.snap")).unwrap();
    assert_eq!(actual, expected);
}
