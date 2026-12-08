//! Dispatch validated trigger actions. Scene operations and target roll requests live below.
mod combat;
mod effects;
mod resources;
mod spawn;
mod visibility;

use super::Firing;
use crate::apply::bump;
use crate::characters::updated_from_rules as updated_character;
use crate::chat::{dice_roll_dto, message_id, posted, system};
use crate::plugins::give_item;
use crate::rule_eval::roll_dice;
use crate::{GameRng, GameState};
use combat::start_combat;
use dnd_protocol::{
    ChatKind, ChatMessageDto, ChatVisibility, Event, SystemMessage, TriggerAction, TriggerDto,
};
use effects::apply_effect;
use resources::change_resource_for_targets;
use spawn::spawn_tokens;
use std::collections::BTreeMap;
use visibility::reveal;

/// One action's events (none when it does not apply, e.g. no character to act on).
pub(super) fn perform(
    work: &GameState,
    trigger: &TriggerDto,
    action: &TriggerAction,
    firing: &Firing,
    vars: &mut BTreeMap<String, i64>,
    ts_ms: i64,
    rng: &mut dyn GameRng,
) -> Vec<Event> {
    let character = firing
        .character
        .and_then(|id| work.characters.get(&id))
        .cloned();
    match action {
        TriggerAction::PluginAction {
            action,
            source,
            target,
            x,
            y,
        } => {
            let Some(source) = source.or(firing.token) else {
                return Vec::new();
            };
            let actor = crate::Actor {
                user_id: dnd_protocol::UserId(trigger.id.0),
                role: dnd_protocol::Role::Gm,
            };
            crate::mechanics::execute(work, source, action, *target, *x, *y, &actor, ts_ms, rng)
                .unwrap_or_default()
        }
        TriggerAction::PlaySound {
            asset,
            volume,
            looped,
        } => work
            .assets
            .get(asset)
            .and_then(|a| crate::library::sound(work, a, *volume, *looped).ok())
            .map(|sound| vec![Event::SoundPlayed { sound }])
            .unwrap_or_default(),
        TriggerAction::StopSound { asset } => vec![Event::SoundStopped { asset_id: *asset }],
        TriggerAction::SpawnTokens {
            character,
            count,
            placement,
        } => spawn_tokens(work, *character, *count, *placement, firing, rng),
        TriggerAction::StartCombat => start_combat(work, firing, rng),
        TriggerAction::ApplyEffect {
            label,
            condition,
            resource,
            dice,
            heal,
            reveal,
            duration,
        } => apply_effect(
            work, label, condition, resource, dice, *heal, reveal, *duration, firing, ts_ms, rng,
        ),
        TriggerAction::PlaySting { asset, volume } => work
            .assets
            .get(asset)
            .and_then(|a| crate::library::sound(work, a, *volume, false).ok())
            .map(|mut sound| {
                sound.sting = true;
                vec![Event::SoundPlayed { sound }]
            })
            .unwrap_or_default(),
        TriggerAction::Reveal { target } => reveal(work, *target),
        TriggerAction::SetNodeVisibility { node, visibility } => work
            .board_nodes
            .get(node)
            .filter(|n| n.visibility != *visibility)
            .and_then(|n| {
                let mut node = n.clone();
                node.visibility = *visibility;
                node.version = bump(node.version).ok()?;
                Some(vec![Event::BoardNodeUpdated { node }])
            })
            .unwrap_or_default(),
        TriggerAction::Chat { text, gm_only } => {
            let mut event = system(SystemMessage::Narration { text: text.clone() }, rng);
            if *gm_only && let Event::ChatMessagePosted { message } = &mut event {
                message.visibility = ChatVisibility::Gm;
            }
            if let Event::ChatMessagePosted { message } = &mut event {
                message.related_characters = firing.character.into_iter().collect();
            }
            vec![event]
        }
        TriggerAction::Roll { dice, label } => {
            let Some(roll) = roll_dice(work, dice, character.as_ref(), vars, rng) else {
                return Vec::new();
            };
            vars.insert("roll".to_owned(), roll.total);
            let name = if label.trim().is_empty() {
                trigger.definition.name.clone()
            } else {
                label.clone()
            };
            vec![posted(ChatMessageDto {
                id: message_id(rng),
                kind: ChatKind::Roll,
                sender: None,
                sender_name: name,
                body: dice.trim().to_owned(),
                roll: Some(dice_roll_dto(&roll)),
                system: None,
                visibility: ChatVisibility::All,
                related_characters: firing.character.into_iter().collect(),
                at_ms: None,
            })]
        }
        TriggerAction::ChangeResource {
            resource,
            dice,
            heal,
            target,
            attack,
            manual,
        } => change_resource_for_targets(
            work,
            trigger,
            *target,
            resource,
            dice,
            *heal,
            attack.as_ref(),
            *manual,
            firing,
            character.as_ref(),
            vars,
            rng,
        ),
        TriggerAction::AddCondition { condition }
        | TriggerAction::RemoveCondition { condition } => (|| {
            let character = character?;
            let rules = work.rules()?;
            let add = matches!(action, TriggerAction::AddCondition { .. });
            if add == character.conditions.contains(condition) {
                return None;
            }
            let conditions: Vec<String> = rules
                .conditions
                .iter()
                .filter(|c| {
                    if c.id == *condition {
                        add
                    } else {
                        character.conditions.contains(&c.id)
                    }
                })
                .map(|c| c.id.clone())
                .collect();
            let updated = updated_character(work, &character, |c| c.conditions = conditions)?;
            Some(vec![
                updated,
                crate::chat::system_for_character(
                    character.id,
                    SystemMessage::ConditionChanged {
                        name: character.name.clone(),
                        condition: condition.clone(),
                        added: add,
                    },
                    rng,
                ),
            ])
        })()
        .unwrap_or_default(),
        TriggerAction::GiveItem { name } => (|| {
            let character = character?;
            let sheet = give_item(work, &character.sheet_json, name).ok()?;
            let updated = updated_character(work, &character, |c| c.sheet_json = sheet)?;
            Some(vec![
                updated,
                crate::chat::system_for_character(
                    character.id,
                    SystemMessage::ItemGiven {
                        name: character.name.clone(),
                        item: name.clone(),
                    },
                    rng,
                ),
            ])
        })()
        .unwrap_or_default(),
    }
}
