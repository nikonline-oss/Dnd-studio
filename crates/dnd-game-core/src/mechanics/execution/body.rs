//! Explicit preparation, target resolution and completion in the original order.

use super::super::{action_costs, character, eligible, emit, invalid, number, roll_event};
use super::{Completion, ExecutionContext, ExecutionPhase, finish, targets};
use crate::resources::apply_resource_change_delta;
use crate::rule_eval::roll_dice;
use crate::{Actor, GameRng, GameState};
use dnd_protocol::*;
use std::collections::BTreeMap;

#[allow(clippy::too_many_arguments)]
pub(crate) fn execute_body(
    state: &GameState,
    source_id: TokenId,
    action_id: &str,
    target_id: Option<TokenId>,
    x: i64,
    y: i64,
    actor: &Actor,
    at_ms: i64,
    rng: &mut dyn GameRng,
    phase: ExecutionPhase,
) -> Result<Vec<Event>, RejectReason> {
    let mut action = match &phase {
        ExecutionPhase::Resume(_, _, Some(definition)) => definition.as_ref().clone(),
        _ => crate::sheet_actions::resolve(state, source_id, action_id).ok_or_else(invalid)?,
    };
    if let ExecutionPhase::Resume(costs, _, _) = &phase {
        action.cost = None;
        action.costs = costs
            .iter()
            .map(|cost| ActionCost {
                scope: CostScope::Always,
                feature: None,
                resource: cost.resource.clone(),
                amount: cost.amount.to_string(),
                on_resolution: false,
            })
            .collect();
    }
    let source = state.tokens.get(&source_id).ok_or(RejectReason::NotFound)?;
    if !eligible(state, source, &action) {
        return Err(invalid());
    }
    let map = state
        .maps
        .get(&source.map_id)
        .ok_or(RejectReason::NotFound)?;
    let target_id = if action.target_self {
        Some(source_id)
    } else {
        target_id
    };
    let target = target_id.and_then(|id| state.tokens.get(&id));
    let (x, y) = if action.radius_cells.is_none() {
        let t = target.ok_or_else(invalid)?;
        if t.map_id != source.map_id {
            return Err(invalid());
        }
        (t.x, t.y)
    } else {
        (x, y)
    };
    if !(0..=map.width * 16).contains(&x) || !(0..=map.height * 16).contains(&y) {
        return Err(invalid());
    }
    let cell = map.grid.cell_size * 16.0;
    let dx = (source.x - x).abs() as f64;
    let dy = (source.y - y).abs() as f64;
    let distance = match action.distance_metric {
        DistanceMetric::Euclidean => dx.hypot(dy),
        DistanceMetric::Chebyshev => dx.max(dy),
    };
    let allowance = if action.radius_cells.is_none() {
        target.map_or(0.0, |t| {
            ((source.scale + t.scale) / 2.0 - 1.0).max(0.0) * cell
        })
    } else {
        0.0
    };
    if distance
        > number(state, character(state, source)?, &action.range_cells)? as f64 * cell
            + allowance
            + 1.0
    {
        return Err(invalid());
    }
    if !crate::spatial::permits(state, &action, source, (x, y)) {
        return Err(invalid());
    }
    let visible = crate::PlayersSee::of(state);
    if actor.role == Role::Player && target_id.is_some_and(|id| !visible.tokens.contains(&id)) {
        return Err(RejectReason::Forbidden);
    }
    let source_char = character(state, source)?.clone();
    let condition_turn = if action.turn_condition.is_some() {
        Some(
            state
                .combats
                .values()
                .find_map(|combat| {
                    let turn = combat.turn?;
                    state
                        .combatants
                        .get(&turn)
                        .filter(|c| {
                            c.character_id == Some(source_char.id) && combat.map_id == source.map_id
                        })
                        .map(|_| (combat.id, turn, combat.round))
                })
                .ok_or_else(invalid)?,
        )
    } else {
        None
    };
    let mut work = state.clone();
    let mut events = Vec::new();
    let vars = BTreeMap::new();
    let mut payable = action.clone();
    if matches!(phase, ExecutionPhase::Prepare) {
        payable.costs.retain(|c| !c.on_resolution);
    }
    for (cost, amount) in action_costs(state, &source_char, &payable)? {
        let current = work.characters.get(&source_char.id).ok_or_else(invalid)?;
        let (change, delta) =
            apply_resource_change_delta(&work, current, &cost, amount, false, rng);
        if delta != Some(-amount) {
            return Err(invalid());
        }
        emit(&mut work, &mut events, change);
    }
    if matches!(phase, ExecutionPhase::Prepare) {
        let released = crate::maintained::release_for_action(&work, source, &action)?;
        emit(&mut work, &mut events, released);
        if !visible.tokens.contains(&source.id) {
            for event in &mut events {
                if let Event::ChatMessagePosted { message } = event {
                    message.visibility = ChatVisibility::Gm;
                }
            }
        }
        return Ok(events);
    }
    let damage = roll_dice(&work, &action.damage_dice, Some(&source_char), &vars, rng)
        .ok_or_else(invalid)?;
    if (action.turn_condition.is_none() && action.maintain.is_none())
        || action.damage_dice.trim() != "0"
    {
        events.push(roll_event(
            state,
            source,
            None,
            &action.label,
            &damage,
            at_ms,
            rng,
        ));
    }
    let targets: Vec<_> = state
        .tokens
        .values()
        .filter(|t| {
            t.map_id == source.map_id
                && if let Some(radius) = action.radius_cells {
                    ((t.x - x) as f64).hypot((t.y - y) as f64) <= f64::from(radius) * cell
                } else {
                    Some(t.id) == target_id
                }
        })
        .filter(|t| crate::spatial::area_permits(state, &action, source.map_id, (x, y), (t.x, t.y)))
        .cloned()
        .collect();
    let maintained_targets: Vec<_> = targets
        .iter()
        .filter(|t| t.character_id.is_some())
        .map(|t| t.id)
        .collect();
    let context = ExecutionContext {
        state,
        source,
        source_char: &source_char,
        damage: &damage,
        visible: &visible,
        source_id,
        cell,
        at_ms,
    };
    if action.save_prompt {
        let root = match &phase {
            ExecutionPhase::Resume(_, id, _) => Some(*id),
            _ => None,
        };
        let pending = crate::saves::start(
            &work,
            source,
            &action,
            &targets,
            damage.total.max(0),
            root,
            at_ms,
            rng,
        )?;
        emit(&mut work, &mut events, pending);
    }
    targets::resolve(&context, &action, targets, &mut work, &mut events, rng)?;
    finish::complete(
        &context,
        action,
        Completion {
            maintained_targets,
            condition_turn,
            x,
            y,
        },
        &mut work,
        &mut events,
        rng,
    )?;
    Ok(events)
}
