//! Resolve each target once with the original per-target roll context.

use super::super::{apply_damage, character, emit, invalid, number, roll_event};
use super::{ExecutionContext, variables};
use crate::rule_eval::{expr_holds, roll_dice};
use crate::{GameRng, GameState};
use dnd_protocol::*;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn resolve(
    context: &ExecutionContext<'_>,
    action: &PluginAction,
    targets: Vec<TokenDto>,
    work: &mut GameState,
    events: &mut Vec<Event>,
    rng: &mut dyn GameRng,
) -> Result<(), RejectReason> {
    let state = context.state;
    let source = context.source;
    let source_char = context.source_char;
    let damage = context.damage;
    let visible = context.visible;
    let cell = context.cell;
    let at_ms = context.at_ms;
    let mut seen = BTreeSet::new();
    for token in targets {
        if action.save_prompt {
            continue;
        }
        let Ok(c) = character(work, &token).cloned() else {
            continue;
        };
        if !seen.insert(c.id) {
            continue;
        }
        let mut vars = BTreeMap::new();
        if let Some(dice) = &action.attack_dice {
            let dx = (source.x - token.x).abs() as f64;
            let dy = (source.y - token.y).abs() as f64;
            let delta = match action.distance_metric {
                DistanceMetric::Euclidean => dx.hypot(dy),
                DistanceMetric::Chebyshev => dx.max(dy),
            };
            let distance = ((delta / cell) - ((source.scale + token.scale) / 2.0 - 1.0))
                .max(0.0)
                .ceil() as i64;
            let roll = crate::modifiers::roll(
                work,
                dice,
                crate::modifiers::RollContext {
                    actor: source_char,
                    target: Some(&c),
                    kind: RollKind::Attack,
                    tags: &action.tags,
                    distance: Some(distance),
                },
                rng,
            )?;
            events.push(roll_event(
                state,
                source,
                Some(&token),
                &action.label,
                &roll,
                at_ms,
                rng,
            ));
            variables::record(&mut vars, &roll);
            if !action
                .hit
                .as_ref()
                .is_none_or(|hit| expr_holds(work, &c, &vars, hit))
            {
                continue;
            }
        }
        let mut amount = damage.total.max(0);
        if action
            .critical_if
            .as_ref()
            .is_some_and(|test| expr_holds(work, source_char, &vars, test))
            && let Some(dice) = &action.critical_dice
        {
            amount = amount.saturating_add(
                roll_dice(work, dice, Some(source_char), &vars, rng)
                    .ok_or_else(invalid)?
                    .total
                    .max(0),
            );
        }
        if let Some(dice) = &action.save_dice {
            let roll = crate::modifiers::roll(
                work,
                dice,
                crate::modifiers::RollContext {
                    actor: &c,
                    target: Some(source_char),
                    kind: RollKind::Save,
                    tags: &action.tags,
                    distance: None,
                },
                rng,
            )?;
            events.push(roll_event(
                state,
                source,
                Some(&token),
                &action.label,
                &roll,
                at_ms,
                rng,
            ));
            variables::record(&mut vars, &roll);
            if let Some(dc) = &action.save_dc {
                vars.insert("difficulty".into(), number(work, source_char, dc)?);
            }
            if action
                .hit
                .as_ref()
                .is_some_and(|hit| expr_holds(work, &c, &vars, hit))
            {
                amount /= i64::from(action.save_divisor.max(1));
            }
        }
        if amount == 0 {
            continue;
        }
        let mut change = apply_damage(work, &c, action, amount, at_ms, rng)?;
        if !visible.tokens.contains(&token.id) || !visible.tokens.contains(&source.id) {
            for event in &mut change {
                if let Event::ChatMessagePosted { message } = event {
                    message.visibility = ChatVisibility::Gm;
                }
            }
        }
        emit(work, events, change);
    }
    Ok(())
}
