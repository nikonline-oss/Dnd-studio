//! Resume or cancel saved trigger barriers after authoritative action/roll results.
use super::{
    Firing,
    runtime::{run_steps, set_action_result},
};
use crate::apply::bump;
use crate::evolve::evolve;
use crate::{GameRng, GameState};
use dnd_protocol::{Event, RollRequestDto, RollRequestStatus, SystemMessage};
use std::collections::BTreeMap;

/// Resume only from authoritative root results. Script effects never recursively fire triggers.
pub(crate) fn resume(
    before: &GameState,
    events: &[Event],
    ts_ms: i64,
    rng: &mut dyn GameRng,
) -> Vec<Event> {
    if before.plugin_runtime.trigger_runs.is_empty() && !events.iter().any(|e| matches!(e, Event::PluginRuntimeUpdated { runtime } if !runtime.trigger_runs.is_empty())) { return Vec::new(); }
    let mut work = before.clone();
    for event in events {
        evolve(&mut work, event);
    }
    let results: BTreeMap<_, _> = events
        .iter()
        .filter_map(|event| match event {
            Event::ChatMessagePosted { message } => match &message.system {
                Some(SystemMessage::PluginActionResolved {
                    action: Some(id),
                    outcome,
                    ..
                }) => Some((*id, *outcome)),
                _ => None,
            },
            _ => None,
        })
        .collect();
    let mut out = Vec::new();
    for run in work.plugin_runtime.trigger_runs.clone() {
        let trigger = work
            .triggers
            .get(&run.trigger)
            .filter(|t| t.version == run.version && t.definition.enabled)
            .cloned();
        let context_exists = run.map.is_none_or(|id| work.maps.contains_key(&id))
            && run
                .character
                .is_none_or(|id| work.characters.contains_key(&id))
            && run.token.is_none_or(|id| {
                work.tokens
                    .get(&id)
                    .is_some_and(|t| run.character.is_none_or(|c| t.character_id == Some(c)))
            });
        if !run.rolls.is_empty() {
            let requests: Option<Vec<_>> = run
                .rolls
                .iter()
                .map(|id| work.roll_requests.get(id))
                .collect();
            let valid = trigger.is_some()
                && context_exists
                && requests.as_ref().is_some_and(|requests| {
                    requests
                        .iter()
                        .all(|r| r.status != RollRequestStatus::Cancelled)
                });
            if valid
                && requests.as_ref().is_some_and(|requests| {
                    requests
                        .iter()
                        .any(|r| r.status == RollRequestStatus::Pending)
                })
            {
                continue;
            }
            let mut vars = run.variables.clone();
            if valid {
                let requests = requests.unwrap_or_default();
                let sum = |f: fn(&RollRequestDto) -> Option<i64>| {
                    requests
                        .iter()
                        .fold(0_i64, |sum, r| sum.saturating_add(f(r).unwrap_or(0)))
                        .clamp(
                            -dnd_protocol::validate::MAX_SAFE_INTEGER,
                            dnd_protocol::validate::MAX_SAFE_INTEGER,
                        )
                };
                vars.insert(
                    "roll.count".into(),
                    i64::try_from(requests.len()).unwrap_or(0),
                );
                vars.insert("roll.total".into(), sum(|r| r.total));
                vars.insert("roll.delta".into(), sum(|r| r.delta));
            }
            work.plugin_runtime
                .trigger_runs
                .retain(|r| r.action != run.action);
            out.push(crate::mechanics::runtime_event(&work));
            if valid {
                if let Some(trigger) = trigger {
                    let firing = Firing::from_pending(&run, &vars);
                    out.extend(run_steps(
                        &mut work,
                        &trigger,
                        &firing,
                        &mut vars,
                        usize::from(run.next_step),
                        ts_ms,
                        rng,
                    ));
                }
            } else {
                // Drop remaining obligations without reversing previously completed requests.
                for id in &run.rolls {
                    if let Some(request) = work.roll_requests.get(id)
                        && request.status == RollRequestStatus::Pending
                        && let Ok(version) = bump(request.version)
                    {
                        let mut request = request.clone();
                        request.status = RollRequestStatus::Cancelled;
                        request.version = version;
                        let event = Event::RollRequestUpdated { request };
                        evolve(&mut work, &event);
                        out.push(event);
                    }
                }
            }
            continue;
        }
        let result = results.get(&run.action).copied();
        if trigger.is_some()
            && context_exists
            && result.is_none()
            && (work
                .plugin_runtime
                .action_stacks
                .iter()
                .any(|s| s.id == run.action)
                || work.plugin_runtime.saves.iter().any(|s| s.id == run.action))
        {
            continue;
        }
        work.plugin_runtime
            .trigger_runs
            .retain(|r| r.action != run.action);
        out.push(crate::mechanics::runtime_event(&work));
        if let (Some(trigger), Some(result)) = (trigger, result)
            && context_exists
            && matches!(
                result,
                dnd_protocol::ActionResolution::Completed
                    | dnd_protocol::ActionResolution::Countered
            )
        {
            let firing = Firing::from_pending(&run, &run.variables);
            let mut vars = run.variables;
            set_action_result(&mut vars, result);
            out.extend(run_steps(
                &mut work,
                &trigger,
                &firing,
                &mut vars,
                usize::from(run.next_step),
                ts_ms,
                rng,
            ));
        }
    }
    out
}
