//! Open a combat on the firing map, roll initiative and initialize turn economy.
use super::super::Firing;
use crate::chat::{DiceRngAdapter, dice_roll_dto, message_id, posted};
use crate::combat::initiative_expression;
use crate::evolve::evolve;
use crate::plugins::CharacterFields;
use crate::rng::entity_id as fresh_id;
use crate::{GameRng, GameState};
use dnd_protocol::{
    ChatKind, ChatMessageDto, ChatVisibility, CombatDto, CombatId, CombatantDto, CombatantId,
    Event, MAX_COMBATANTS, TokenLayer, Version,
};

/// Opens a combat on the firing map: visible character tokens join and roll initiative at once.
pub(super) fn start_combat(work: &GameState, firing: &Firing, rng: &mut dyn GameRng) -> Vec<Event> {
    let Some(map_id) = firing.map_id else {
        return Vec::new();
    };
    if work.combats.values().any(|c| c.map_id == map_id) {
        return Vec::new();
    }
    let combat_id = CombatId(fresh_id(rng));
    let mut events = vec![Event::CombatStarted {
        combat: CombatDto {
            id: combat_id,
            map_id,
            round: 1,
            turn: None,
            version: Version::INITIAL,
        },
    }];
    let mut sort_order = 0;
    for token in work.tokens.values().filter(|t| {
        t.map_id == map_id && t.visible && t.layer != TokenLayer::Gm && t.character_id.is_some()
    }) {
        if sort_order >= MAX_COMBATANTS {
            break;
        }
        let Some(character_id) = token.character_id else {
            continue;
        };
        let character = work.characters.get(&character_id);
        let name = if token.name.is_empty() {
            character.map_or_else(String::new, |c| c.name.clone())
        } else {
            token.name.clone()
        };
        let sheet = character.map(|c| c.sheet_json.as_str());
        let expression = work
            .rules()
            .map_or_else(|| initiative_expression(sheet), |r| r.initiative.as_str());
        let initiative = dnd_dice::Expr::parse(expression)
            .and_then(|e| e.roll(&CharacterFields::new(work, sheet), &mut DiceRngAdapter(rng)))
            .ok();
        if let Some(roll) = &initiative {
            events.push(posted(ChatMessageDto {
                id: message_id(rng),
                kind: ChatKind::Roll,
                sender: None,
                sender_name: name.clone(),
                body: expression.to_owned(),
                roll: Some(dice_roll_dto(roll)),
                system: None,
                visibility: ChatVisibility::All,
                related_characters: character.map(|c| c.id).into_iter().collect(),
                at_ms: None,
            }));
        }
        events.push(Event::CombatantAdded {
            combatant: CombatantDto {
                id: CombatantId(fresh_id(rng)),
                combat_id,
                token_id: Some(token.id),
                character_id: Some(character_id),
                name,
                initiative: initiative.map(|r| r.total),
                sort_order: i64::try_from(sort_order).unwrap_or(i64::MAX),
                version: Version::INITIAL,
            },
        });
        sort_order += 1;
    }
    let mut initialized = work.clone();
    for e in &events {
        evolve(&mut initialized, e);
    }
    if let Some(combat) = initialized.combats.get(&combat_id) {
        events.extend(crate::economy::refresh(&initialized, combat, true, rng));
    }

    events
}
