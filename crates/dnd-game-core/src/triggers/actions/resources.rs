//! Targeted automatic resource changes and manual roll requests for trigger steps.
use super::super::{Firing, targets::target_pairs};
use crate::chat::{dice_roll_dto, message_id, posted};
use crate::resources::apply_resource_change;
use crate::rng::entity_id as fresh_id;
use crate::rule_eval::{expr_holds, roll_dice};
use crate::{GameRng, GameState};
use dnd_protocol::{
    AttackCheck, CharacterDto, ChatKind, ChatMessageDto, ChatVisibility, Event, ResourceTarget,
    RollRequestDto, RollRequestId, RollRequestStatus, SystemMessage, TokenId, TriggerDto, Version,
};
use std::collections::BTreeMap;

/// Damage/healing of the step's targets. Zone targets match the zone name on the firing map;
/// without a map context zone/map targets change nothing. A character takes the change once,
/// however many of its tokens qualify.
/// Auto: one shared roll, or — with `attack` — a roll per target applying only on a hit.
/// Manual: a `RollRequested` event per target instead of any rolls; controllers fulfill them.
#[allow(clippy::too_many_arguments)]
pub(super) fn change_resource_for_targets(
    work: &GameState,
    trigger: &TriggerDto,
    target: ResourceTarget,
    resource: &str,
    dice: &str,
    heal: bool,
    attack: Option<&AttackCheck>,
    manual: bool,
    firing: &Firing,
    activator: Option<&CharacterDto>,
    vars: &BTreeMap<String, i64>,
    rng: &mut dyn GameRng,
) -> Vec<Event> {
    let pairs = target_pairs(work, target, firing, activator);
    if manual {
        return request_rolls(work, trigger, pairs, resource, dice, heal, attack, rng);
    }
    if pairs.is_empty() {
        return Vec::new();
    }
    if let Some(attack) = attack {
        // Per target: the attack roll uses the activator's fields and the step variables; the
        // `hit` condition reads the target's fields with `@total` = the attack roll. Damage on
        // a hit only; the roll is posted either way.
        let mut events = Vec::new();
        for (character, _) in &pairs {
            let Some(roll) = roll_dice(work, &attack.dice, activator, vars, rng) else {
                continue;
            };
            events.push(posted(ChatMessageDto {
                id: message_id(rng),
                kind: ChatKind::Roll,
                sender: None,
                sender_name: format!("{} → {}", trigger.definition.name, character.name),
                body: attack.dice.trim().to_owned(),
                roll: Some(dice_roll_dto(&roll)),
                system: None,
                visibility: ChatVisibility::All,
                related_characters: [Some(character.id), activator.map(|c| c.id)]
                    .into_iter()
                    .flatten()
                    .collect(),
                at_ms: None,
            }));
            let mut hit_vars = vars.clone();
            hit_vars.insert("total".to_owned(), roll.total);
            if !expr_holds(work, character, &hit_vars, &attack.hit) {
                continue;
            }
            let Some(amount) = roll_dice(work, dice, activator, vars, rng).map(|r| r.total.max(0))
            else {
                continue;
            };
            events.extend(apply_resource_change(
                work, character, resource, amount, heal, rng,
            ));
        }
        return events;
    }
    let Some(amount) = roll_dice(work, dice, activator, vars, rng).map(|roll| roll.total.max(0))
    else {
        return Vec::new();
    };
    let mut events = Vec::new();
    for (character, _) in &pairs {
        events.extend(apply_resource_change(
            work, character, resource, amount, heal, rng,
        ));
    }
    events
}

/// Manual mode: a pending request per target character, rolled by whoever controls them.
#[allow(clippy::too_many_arguments)]
fn request_rolls(
    work: &GameState,
    trigger: &TriggerDto,
    pairs: Vec<(CharacterDto, Option<TokenId>)>,
    resource: &str,
    dice: &str,
    heal: bool,
    attack: Option<&AttackCheck>,
    rng: &mut dyn GameRng,
) -> Vec<Event> {
    let mut events = Vec::new();
    for (character, token) in pairs {
        let pending = events
            .iter()
            .filter(|e| matches!(e, Event::RollRequested { .. }))
            .count();
        if work.roll_requests.len() + pending >= dnd_protocol::MAX_ROLL_REQUESTS {
            break;
        }
        // One pending request per trigger and character: a re-fire stacks no debt.
        let duplicate = work.roll_requests.values().any(|r| {
            r.trigger == Some(trigger.id)
                && r.character == character.id
                && matches!(r.status, RollRequestStatus::Pending)
        });
        if duplicate {
            continue;
        }
        let Some(id) = (0..32).find_map(|_| {
            let id = RollRequestId(fresh_id(rng));
            (!work.roll_requests.contains_key(&id)
                && !events
                    .iter()
                    .any(|e| matches!(e, Event::RollRequested { request } if request.id == id)))
            .then_some(id)
        }) else {
            break;
        };
        let request = RollRequestDto {
            id,
            label: trigger.definition.name.clone(),
            trigger: Some(trigger.id),
            group: None,
            character: character.id,
            token,
            dice: attack
                .map(|a| a.dice.clone())
                .unwrap_or_else(|| dice.to_owned()),
            hit: attack.map(|a| a.hit.clone()),
            resource: resource.to_owned(),
            damage_dice: dice.to_owned(),
            heal,
            status: RollRequestStatus::Pending,
            total: None,
            delta: None,
            version: Version::INITIAL,
        };
        let mut notification = crate::chat::system_for_character(
            character.id,
            SystemMessage::RollRequested {
                name: character.name.clone(),
                label: trigger.definition.name.clone(),
            },
            rng,
        );
        if let Event::ChatMessagePosted { message } = &mut notification {
            message.visibility = ChatVisibility::Gm;
        }
        events.push(notification);
        events.push(Event::RollRequested { request });
    }
    events
}
