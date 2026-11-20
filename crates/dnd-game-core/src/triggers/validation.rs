//! Normalize/validate trigger definitions before they can enter authoritative game state.
use super::scope::effective_maps;
use crate::GameState;
use crate::apply::{MAX_NAME_LEN, valid_name};
use crate::resources::resource_path;
use dnd_expr::Expr;
use dnd_protocol::{
    MAX_SPAWN_TOKENS, MAX_TRIGGER_STEPS, MAX_TRIGGER_TEXT, RejectReason, ResourceTarget,
    RevealTarget, SpawnPlacement, TriggerAction, TriggerDef, TriggerEvent,
};

const MAX_EXPRESSION_LEN: usize = 1024;
const MAX_TRIGGER_TOKENS: usize = 100;

/// A definition whose references exist and whose expressions and dice parse; names trimmed.
pub(super) fn valid_definition(
    state: &GameState,
    def: &TriggerDef,
) -> Result<TriggerDef, RejectReason> {
    let mut def = def.clone();
    def.name = valid_name(&def.name, "name")?;
    if def.map_ids.len() > 100 || def.map_ids.iter().any(|id| !state.maps.contains_key(id)) {
        return Err(RejectReason::invalid("map_ids"));
    }
    def.map_ids.sort();
    def.map_ids.dedup();
    if def.map_ids.is_empty() {
        def.map_ids = effective_maps(state, &def);
    }
    let rules = state.rules();
    match &mut def.event {
        TriggerEvent::RollInZone { zone, rolls } => {
            if !state.zones.contains_key(zone) {
                return Err(RejectReason::invalid("event"));
            }
            let known = |id: &String| rules.is_some_and(|r| r.rolls.iter().any(|d| d.id == *id));
            if !rolls.iter().all(known) {
                return Err(RejectReason::invalid("event"));
            }
        }
        TriggerEvent::TokenEnteredZone { zone } => {
            if !state.zones.contains_key(zone) {
                return Err(RejectReason::invalid("event"));
            }
        }
        TriggerEvent::Manual => {}
        TriggerEvent::ItemReceived { name } => {
            *name = valid_name(name, "event")?;
        }
    }
    if def.tokens.len() > MAX_TRIGGER_TOKENS
        || !def.tokens.iter().all(|t| state.tokens.contains_key(t))
    {
        return Err(RejectReason::invalid("tokens"));
    }
    if let Some(condition) = &def.condition {
        valid_expression(condition, "condition")?;
    }
    if def.steps.is_empty() || def.steps.len() > MAX_TRIGGER_STEPS {
        return Err(RejectReason::invalid("steps"));
    }
    for step in &mut def.steps {
        if let Some(when) = &step.when {
            valid_expression(when, "steps")?;
        }
        valid_action(state, &mut step.action)?;
    }
    Ok(def)
}

fn valid_expression(expression: &str, field: &str) -> Result<(), RejectReason> {
    if expression.len() > MAX_EXPRESSION_LEN || Expr::parse(expression).is_err() {
        return Err(RejectReason::invalid(field));
    }
    Ok(())
}

fn valid_action(state: &GameState, action: &mut TriggerAction) -> Result<(), RejectReason> {
    let invalid = || RejectReason::invalid("steps");
    let dice_ok = |dice: &str| dice.len() <= 256 && dnd_dice::Expr::parse(dice).is_ok();
    let rules = state.rules();
    let ok = match action {
        TriggerAction::PluginAction {
            action,
            source,
            target,
            x,
            y,
        } => {
            rules.is_some_and(|r| {
                r.mechanics
                    .actions
                    .iter()
                    .any(|a| a.id == *action && a.interrupt.is_none())
            }) && source.is_none_or(|s| state.tokens.contains_key(&s))
                && target.is_none_or(|t| state.tokens.contains_key(&t))
                && *x >= 0
                && *y >= 0
        }
        TriggerAction::Reveal { target } => match target {
            RevealTarget::Node { id } => state.board_nodes.contains_key(id),
            RevealTarget::Board { id } => state.boards.contains_key(id),
            RevealTarget::Map { id } => state.maps.contains_key(id),
            RevealTarget::Journal { id } => state.journal.contains_key(id),
            RevealTarget::Token { id } => state.tokens.contains_key(id),
        },
        TriggerAction::SetNodeVisibility { node, .. } => state.board_nodes.contains_key(node),
        TriggerAction::PlaySound { asset, volume, .. }
        | TriggerAction::PlaySting { asset, volume } => {
            *volume <= dnd_protocol::MAX_VOLUME
                && state
                    .assets
                    .get(asset)
                    .is_some_and(|a| a.usage == dnd_protocol::AssetUsage::Audio)
        }
        TriggerAction::StopSound { asset } => asset.is_none_or(|a| {
            state
                .assets
                .get(&a)
                .is_some_and(|a| a.usage == dnd_protocol::AssetUsage::Audio)
        }),
        TriggerAction::SpawnTokens {
            character,
            count,
            placement,
        } => {
            state.characters.contains_key(character)
                && *count >= 1
                && usize::from(*count) <= MAX_SPAWN_TOKENS
                && match placement {
                    SpawnPlacement::Point { .. } => true,
                    SpawnPlacement::Zone { id } => state.zones.contains_key(id),
                }
        }
        TriggerAction::StartCombat => true,
        TriggerAction::ApplyEffect {
            label,
            condition,
            resource,
            dice,
            reveal,
            duration,
            ..
        } => {
            *label = label.trim().to_owned();
            // A reveal list is a set of known rows, no duplicates (ADR-0061).
            reveal.sort_unstable();
            reveal.dedup();
            let span_ok = match duration {
                dnd_protocol::EffectDurationDef::Rounds { rounds }
                | dnd_protocol::EffectDurationDef::Turns { turns: rounds } => {
                    *rounds >= 1 && *rounds <= dnd_protocol::MAX_EFFECT_SPAN
                }
                dnd_protocol::EffectDurationDef::GameTime { seconds } => {
                    (1..=604_800).contains(seconds)
                }
                dnd_protocol::EffectDurationDef::RealTime { minutes } => {
                    *minutes >= 1 && *minutes <= dnd_protocol::MAX_EFFECT_MINUTES
                }
            };
            let condition_ok = condition.as_ref().is_none_or(|c| {
                rules.is_some_and(|r| r.conditions.iter().any(|known| known.id == *c))
            });
            let change_ok = match (resource, dice) {
                (None, None) => true,
                (Some(resource), Some(dice)) => {
                    dice_ok(dice) && resource_path(state, resource).is_some()
                }
                _ => false,
            };
            span_ok
                && condition_ok
                && change_ok
                && !label.is_empty()
                && label.chars().count() <= dnd_protocol::MAX_EFFECT_LABEL
        }
        TriggerAction::Chat { text, .. } => {
            *text = text.trim().to_owned();
            !text.is_empty() && text.chars().count() <= MAX_TRIGGER_TEXT
        }
        TriggerAction::Roll { dice, label } => {
            *label = label.trim().to_owned();
            dice_ok(dice) && label.chars().count() <= MAX_NAME_LEN
        }
        TriggerAction::ChangeResource {
            resource,
            dice,
            target,
            attack,
            ..
        } => {
            dice_ok(dice)
                && resource_path(state, resource).is_some()
                && match target {
                    ResourceTarget::Activator | ResourceTarget::Map => true,
                    ResourceTarget::Zone { id } => state.zones.contains_key(id),
                }
                && attack.as_ref().is_none_or(|check| {
                    dice_ok(&check.dice)
                        && !check.hit.trim().is_empty()
                        && Expr::parse(&check.hit).is_ok()
                })
        }
        TriggerAction::AddCondition { condition }
        | TriggerAction::RemoveCondition { condition } => {
            rules.is_some_and(|r| r.conditions.iter().any(|c| c.id == *condition))
        }
        TriggerAction::GiveItem { name } => {
            *name = valid_name(name, "steps")?;
            rules.is_some_and(|r| r.inventory.is_some())
        }
    };
    if ok { Ok(()) } else { Err(invalid()) }
}
