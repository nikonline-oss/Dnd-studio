//! Answer and revalidate ordered movement reaction offers.

use super::super::availability::enabled;
use super::super::{character, eligible, emit, execute, invalid, runtime_event};
use super::movement;
use crate::rule_eval::expr_holds;
use crate::{Actor, GameRng, GameState};
use dnd_protocol::*;
use std::collections::BTreeMap;

pub(in crate::mechanics) fn resolve(
    state: &GameState,
    movement_id: IntentId,
    source: TokenId,
    accept: bool,
    actor: &Actor,
    at_ms: i64,
    rng: &mut dyn GameRng,
) -> Result<Vec<Event>, RejectReason> {
    let pending = state
        .plugin_runtime
        .movements
        .iter()
        .find(|m| m.id == movement_id)
        .ok_or(RejectReason::NotFound)?
        .clone();
    // Stable order for simultaneous reactions. GM may decline the current offer on someone's behalf.
    let offer = pending
        .offers
        .first()
        .filter(|o| o.source == source)
        .ok_or_else(invalid)?
        .clone();
    let mut work = state.clone();
    let mut events = Vec::new();
    if accept {
        let t = state
            .tokens
            .get(&pending.token)
            .ok_or(RejectReason::NotFound)?;
        if offer_valid(&work, &pending, &offer) {
            let changes = execute(
                &work,
                source,
                &offer.action,
                Some(t.id),
                t.x,
                t.y,
                actor,
                at_ms,
                rng,
            )?;
            emit(&mut work, &mut events, changes);
        } else {
            return Err(invalid());
        }
    }
    work.plugin_runtime
        .movements
        .retain(|m| m.id != movement_id);
    let mut pending = pending;
    pending.offers.remove(0);
    let parent = pending.clone();
    pending
        .offers
        .retain(|offer| offer_valid(&work, &parent, offer));
    if let Some(first) = pending.offers.first_mut() {
        first.ready = true;
    }
    pending.handled.push(format!("{}:{}", offer.rule, source));
    if !pending.offers.is_empty() {
        work.plugin_runtime.movements.push(pending);
    } else if work.tokens.get(&pending.token).is_some_and(|t| {
        pending.mode != MovementMode::Voluntary
            || character(&work, t).is_ok_and(|c| {
                work.rules().is_none_or(|r| {
                    expr_holds(&work, c, &BTreeMap::new(), &r.mechanics.movement_condition)
                })
            })
    }) {
        let changes = movement(
            &work,
            pending.token,
            pending.destination_x,
            pending.destination_y,
            pending.mode,
            pending.id,
            pending.handled,
        )?;
        emit(&mut work, &mut events, changes);
    }
    events.push(runtime_event(&work));
    Ok(events)
}

fn offer_valid(state: &GameState, pending: &PendingMovement, offer: &ReactionOffer) -> bool {
    let Some(rules) = state.rules() else {
        return false;
    };
    let Some(hook) = rules
        .mechanics
        .movement_rules
        .iter()
        .find(|h| h.id == offer.rule && h.action == offer.action)
    else {
        return false;
    };
    let Some(action) = rules
        .mechanics
        .actions
        .iter()
        .find(|a| a.id == offer.action)
    else {
        return false;
    };
    let Some(source) = state.tokens.get(&offer.source) else {
        return false;
    };
    let Some(target) = state.tokens.get(&pending.token) else {
        return false;
    };
    let (Ok(sc), Ok(tc)) = (character(state, source), character(state, target)) else {
        return false;
    };
    crate::modifiers::allowed(state, tc, RuleCapability::Provoke)
        && enabled(state, Some(&hook.feature))
        && eligible(state, source, action)
        && source.map_id == target.map_id
        && crate::spatial::permits(state, action, source, (target.x, target.y))
        && expr_holds(state, sc, &BTreeMap::new(), &hook.source_condition)
        && expr_holds(state, tc, &BTreeMap::new(), &hook.target_condition)
}
