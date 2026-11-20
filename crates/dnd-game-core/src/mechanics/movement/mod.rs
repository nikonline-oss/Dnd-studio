//! Movement boundaries, candidate ordering and suspension.

use super::availability::enabled;
use super::{character, eligible, invalid, number};
use crate::GameState;
use crate::rule_eval::expr_holds;
use dnd_protocol::*;
use std::collections::BTreeMap;

mod reactions;
pub(super) use reactions::resolve;

/// Segment exit from the closed reach region, expressed as a fraction of movement.
fn exit_fraction(
    source: &TokenDto,
    moving: &TokenDto,
    x: i64,
    y: i64,
    radius: f64,
    metric: DistanceMetric,
) -> Option<f64> {
    let ax = (moving.x - source.x) as f64;
    let ay = (moving.y - source.y) as f64;
    let bx = (x - source.x) as f64;
    let by = (y - source.y) as f64;
    let distance = |x: f64, y: f64| match metric {
        DistanceMetric::Euclidean => x.hypot(y),
        DistanceMetric::Chebyshev => x.abs().max(y.abs()),
    };
    if distance(ax, ay) > radius + 0.01 || distance(bx, by) <= radius + 0.01 {
        return None;
    }
    // Convex regions: binary search finds the first exit of the segment.
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..48 {
        let mid = (lo + hi) / 2.0;
        if distance(ax + (bx - ax) * mid, ay + (by - ay) * mid) <= radius {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some(lo)
}

pub(super) fn movement(
    state: &GameState,
    id: TokenId,
    x: i64,
    y: i64,
    mode: MovementMode,
    movement_id: IntentId,
    handled: Vec<String>,
) -> Result<Vec<Event>, RejectReason> {
    let token = state.tokens.get(&id).ok_or(RejectReason::NotFound)?;
    let map = state
        .maps
        .get(&token.map_id)
        .ok_or(RejectReason::NotFound)?;
    crate::apply::on_map(map, x, y)?;
    if state
        .plugin_runtime
        .movements
        .iter()
        .any(|m| m.token == id || m.offers.iter().any(|o| o.source == id))
    {
        return Err(RejectReason::invalid("pending_movement"));
    }
    if mode == MovementMode::Voluntary
        && let (Some(rules), Ok(c)) = (state.rules(), character(state, token))
        && !expr_holds(
            state,
            c,
            &BTreeMap::new(),
            &rules.mechanics.movement_condition,
        )
    {
        return Err(invalid());
    }
    if let Ok(c) = character(state, token) {
        if mode == MovementMode::Voluntary
            && !crate::modifiers::allowed(state, c, RuleCapability::Movement)
        {
            return Err(invalid());
        }
        if !crate::modifiers::allowed(state, c, RuleCapability::Provoke) {
            return Ok(vec![Event::TokenMoved { id, x, y }]);
        }
    }
    let mut candidates = Vec::new();
    if let Some(rules) = state.rules() {
        for hook in &rules.mechanics.movement_rules {
            if !enabled(state, Some(&hook.feature)) || !hook.movement_modes.contains(&mode) {
                continue;
            }
            if hook.combat_only && !state.combats.values().any(|c| c.map_id == token.map_id) {
                continue;
            }
            let Ok(target_char) = character(state, token) else {
                continue;
            };
            if !expr_holds(state, target_char, &BTreeMap::new(), &hook.target_condition) {
                continue;
            }
            let Some(action) = rules.mechanics.actions.iter().find(|a| a.id == hook.action) else {
                continue;
            };
            for source in state
                .tokens
                .values()
                .filter(|s| s.id != id && s.map_id == token.map_id)
            {
                let key = format!("{}:{}", hook.id, source.id);
                if handled.contains(&key) || !eligible(state, source, action) {
                    continue;
                }
                if hook.hostile_only
                    && !matches!(
                        (source.disposition, token.disposition),
                        (TokenDisposition::Ally, TokenDisposition::Enemy)
                            | (TokenDisposition::Enemy, TokenDisposition::Ally)
                    )
                {
                    continue;
                }
                let Ok(c) = character(state, source) else {
                    continue;
                };
                if !expr_holds(state, c, &BTreeMap::new(), &hook.source_condition) {
                    continue;
                }
                let reach = number(state, c, &hook.reach_cells)?;
                if reach > 1000 {
                    return Err(invalid());
                }
                if reach <= 0 {
                    continue;
                }
                let radius = (reach as f64 + (source.scale + token.scale) / 2.0 - 1.0)
                    * map.grid.cell_size
                    * 16.0;
                if let Some(fraction) = exit_fraction(source, token, x, y, radius, hook.metric) {
                    let boundary = (
                        token.x + ((x - token.x) as f64 * fraction).trunc() as i64,
                        token.y + ((y - token.y) as f64 * fraction).trunc() as i64,
                    );
                    if !crate::spatial::permits(state, action, source, boundary) {
                        continue;
                    }
                    candidates.push((
                        fraction,
                        source.id,
                        key,
                        ReactionOffer {
                            ready: false,
                            source: source.id,
                            rule: hook.id.clone(),
                            action: action.id.clone(),
                            label: action.label.clone(),
                        },
                    ));
                }
            }
        }
    }
    candidates.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut events = Vec::new();
    if let Some(first) = candidates.first() {
        let fraction = first.0;
        let px = token.x + (((x - token.x) as f64 * fraction).trunc() as i64);
        let py = token.y + (((y - token.y) as f64 * fraction).trunc() as i64);
        events.push(Event::TokenMoved { id, x: px, y: py });
        let mut next = state.plugin_runtime.clone();
        let mut offers: Vec<ReactionOffer> = candidates
            .into_iter()
            .filter(|c| (c.0 - fraction).abs() < 0.00001)
            .map(|c| c.3)
            .collect();
        if let Some(first) = offers.first_mut() {
            first.ready = true;
        }
        if next.movements.len() >= 32 {
            return Err(RejectReason::invalid("pending_movement"));
        }
        next.movements.push(PendingMovement {
            id: movement_id,
            token: id,
            destination_x: x,
            destination_y: y,
            mode,
            offers,
            handled,
        });
        events.push(Event::PluginRuntimeUpdated {
            runtime: Box::new(next),
        });
    } else {
        events.push(Event::TokenMoved { id, x, y });
    }
    Ok(events)
}
