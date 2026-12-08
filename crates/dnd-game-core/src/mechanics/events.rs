//! Apply accumulated rule events and construct runtime/roll notifications.

use crate::{GameRng, GameState, evolve};
use dnd_protocol::*;

pub(crate) fn emit(work: &mut GameState, events: &mut Vec<Event>, additions: Vec<Event>) {
    for event in additions {
        evolve(work, &event);
        events.push(event);
    }
}

pub(crate) fn runtime_event(work: &GameState) -> Event {
    Event::PluginRuntimeUpdated {
        runtime: Box::new(work.plugin_runtime.clone()),
    }
}

pub(crate) fn roll_event(
    state: &GameState,
    source: &TokenDto,
    target: Option<&TokenDto>,
    label: &Label,
    roll: &dnd_dice::Roll,
    at_ms: i64,
    rng: &mut dyn GameRng,
) -> Event {
    let visible = crate::visibility::PlayersSee::of(state);
    let public = visible.tokens.contains(&source.id)
        && target.is_none_or(|t| visible.tokens.contains(&t.id));
    crate::chat::posted(ChatMessageDto {
        id: crate::chat::message_id(rng),
        kind: ChatKind::Roll,
        sender: None,
        sender_name: source.name.clone(),
        body: label.get("en").to_owned(),
        roll: Some(crate::chat::dice_roll_dto(roll)),
        system: None,
        visibility: if public {
            ChatVisibility::All
        } else {
            ChatVisibility::Gm
        },
        related_characters: [source.character_id, target.and_then(|t| t.character_id)]
            .into_iter()
            .flatten()
            .collect(),
        at_ms: Some(at_ms),
    })
}
