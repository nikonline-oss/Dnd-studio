//! Ordered script steps and suspension barriers. This module owns continuation creation.
use super::{
    Firing,
    actions::perform,
    condition_holds,
    scope::{available, effective_maps},
    targets::target_pairs,
};
use crate::apply::bump;
use crate::evolve::evolve;
use crate::rng::entity_id as fresh_id;
use crate::{GameRng, GameState};
use dnd_protocol::{
    Event, RollRequestStatus, TriggerAction, TriggerDto, TriggerFiredDto, TriggerId,
};
use std::collections::BTreeMap;

/// Runs a trigger's steps against `work`, which follows every event produced. Returns the events.
pub(super) fn run(
    work: &mut GameState,
    id: TriggerId,
    firing: &Firing,
    ts_ms: i64,
    rng: &mut dyn GameRng,
) -> Vec<Event> {
    let Some(trigger) = work.triggers.get(&id).cloned() else {
        return Vec::new();
    };
    if !available(&trigger, firing.map_id)
        || work.plugin_runtime.trigger_runs.iter().any(|r| {
            r.trigger == id
                && r.map == firing.map_id
                && r.character == firing.character
                && r.token == firing.token
                && !r.rolls.is_empty()
        })
    {
        return Vec::new();
    }
    let mut events = vec![Event::TriggerFired {
        fired: TriggerFiredDto {
            trigger: id,
            name: trigger.definition.name.clone(),
            character: firing.character,
            token: firing.token,
            map_id: firing.map_id,
        },
    }];
    if trigger.definition.once
        && let Ok(version) = bump(trigger.version)
    {
        let mut next = trigger.clone();
        next.version = version;
        if let Some(map_id) = firing.map_id {
            next.fired_maps.push(map_id);
            next.fired_maps.sort();
            next.fired_maps.dedup();
            next.fired = effective_maps(work, &next.definition)
                .iter()
                .all(|id| next.fired_maps.contains(id));
        } else {
            next.fired = true;
        }
        events.push(Event::TriggerUpdated { trigger: next });
        // Marking another map as fired does not edit the script definition.
        let mut runtime = work.plugin_runtime.clone();
        let mut changed = false;
        for run in &mut runtime.trigger_runs {
            if run.trigger == id && run.version == trigger.version {
                run.version = version;
                changed = true;
            }
        }
        if changed {
            events.push(Event::PluginRuntimeUpdated {
                runtime: Box::new(runtime),
            });
        }
    }
    for event in &events {
        evolve(work, event);
    }
    let mut vars = BTreeMap::new();
    if let Some(total) = firing.total {
        vars.insert("total".to_owned(), total);
    }
    events.extend(run_steps(work, &trigger, firing, &mut vars, 0, ts_ms, rng));
    events
}

pub(super) fn set_action_result(
    vars: &mut BTreeMap<String, i64>,
    result: dnd_protocol::ActionResolution,
) {
    for (name, outcome) in [
        ("completed", dnd_protocol::ActionResolution::Completed),
        ("countered", dnd_protocol::ActionResolution::Countered),
        ("cancelled", dnd_protocol::ActionResolution::Cancelled),
        ("invalid", dnd_protocol::ActionResolution::Invalid),
    ] {
        vars.insert(format!("action.{name}"), i64::from(result == outcome));
    }
}
#[allow(clippy::too_many_arguments)]
pub(super) fn run_steps(
    work: &mut GameState,
    trigger: &TriggerDto,
    firing: &Firing,
    vars: &mut BTreeMap<String, i64>,
    start: usize,
    ts_ms: i64,
    rng: &mut dyn GameRng,
) -> Vec<Event> {
    let mut out = Vec::new();
    for (index, step) in trigger.definition.steps.iter().enumerate().skip(start) {
        if !condition_holds(work, step.when.as_deref(), firing, vars) {
            continue;
        }
        let existing: Vec<_> = work
            .plugin_runtime
            .action_stacks
            .iter()
            .map(|s| s.id)
            .chain(work.plugin_runtime.saves.iter().map(|s| s.id))
            .collect();
        let manual = matches!(
            step.action,
            TriggerAction::ChangeResource { manual: true, .. }
        );
        if (manual || matches!(step.action, TriggerAction::PluginAction { .. }))
            && work.plugin_runtime.trigger_runs.len() >= 128
        {
            break;
        }
        let events = perform(work, trigger, &step.action, firing, vars, ts_ms, rng);
        let succeeded = !events.is_empty();
        for event in events {
            evolve(work, &event);
            out.push(event);
        }
        if manual {
            let pairs = if let TriggerAction::ChangeResource { target, .. } = &step.action {
                let activator = firing.character.and_then(|id| work.characters.get(&id));
                target_pairs(work, *target, firing, activator)
            } else {
                Vec::new()
            };
            let rolls: Vec<_> = work
                .roll_requests
                .values()
                .filter(|request| {
                    request.trigger == Some(trigger.id)
                        && request.status == RollRequestStatus::Pending
                        && pairs
                            .iter()
                            .any(|(character, _)| character.id == request.character)
                })
                .map(|request| request.id)
                .collect();
            if !rolls.is_empty() {
                let Some(wait_id) = (0..32).find_map(|_| {
                    let id = dnd_protocol::IntentId(fresh_id(rng));
                    (!work
                        .plugin_runtime
                        .trigger_runs
                        .iter()
                        .any(|r| r.action == id)
                        && !work.plugin_runtime.action_stacks.iter().any(|s| s.id == id))
                    .then_some(id)
                }) else {
                    break;
                };
                // Keep the barrier even at the last step to prevent duplicate re-fires.
                let run = pending_run(work, trigger, firing, vars, index + 1, wait_id, rolls);
                work.plugin_runtime.trigger_runs.push(run);
                out.push(crate::mechanics::runtime_event(work));
                break;
            }
            if work
                .roll_requests
                .values()
                .any(|r| r.trigger == Some(trigger.id) && r.status == RollRequestStatus::Pending)
            {
                break;
            }
            // No targets or a failed step must not reuse previous roll results.
            for name in ["count", "total", "delta"] {
                vars.insert(format!("roll.{name}"), 0);
            }
        }
        if matches!(step.action, TriggerAction::PluginAction { .. }) {
            if let Some(wait_id) = work
                .plugin_runtime
                .action_stacks
                .iter()
                .map(|s| s.id)
                .chain(work.plugin_runtime.saves.iter().map(|s| s.id))
                .find(|id| !existing.contains(id))
            {
                if index + 1 < trigger.definition.steps.len()
                    && work.plugin_runtime.trigger_runs.len() < 128
                {
                    let run =
                        pending_run(work, trigger, firing, vars, index + 1, wait_id, Vec::new());
                    work.plugin_runtime.trigger_runs.push(run);
                    out.push(crate::mechanics::runtime_event(work));
                }
                break;
            }
            set_action_result(
                vars,
                if succeeded {
                    dnd_protocol::ActionResolution::Completed
                } else {
                    dnd_protocol::ActionResolution::Invalid
                },
            );
        }
    }
    out
}

/// One persisted barrier layout for manual rolls and plugin action continuations.
fn pending_run(
    work: &GameState,
    trigger: &TriggerDto,
    firing: &Firing,
    vars: &BTreeMap<String, i64>,
    next_step: usize,
    action: dnd_protocol::IntentId,
    rolls: Vec<dnd_protocol::RollRequestId>,
) -> dnd_protocol::PendingTriggerRun {
    dnd_protocol::PendingTriggerRun {
        rolls,
        action,
        trigger: trigger.id,
        version: work
            .triggers
            .get(&trigger.id)
            .map_or(trigger.version, |t| t.version),
        map: firing.map_id,
        character: firing.character,
        token: firing.token,
        next_step: u16::try_from(next_step).unwrap_or(u16::MAX),
        variables: vars.clone(),
    }
}
