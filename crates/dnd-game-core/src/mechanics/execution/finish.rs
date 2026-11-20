//! Complete maintenance, turn effects, presentation and private notifications.

use super::super::{emit, invalid, runtime_event};
use super::{Completion, ExecutionContext};
use crate::{GameRng, GameState};
use dnd_protocol::*;

pub(super) fn complete(
    context: &ExecutionContext<'_>,
    action: PluginAction,
    completion: Completion,
    work: &mut GameState,
    events: &mut Vec<Event>,
    rng: &mut dyn GameRng,
) -> Result<(), RejectReason> {
    let source = context.source;
    let source_id = context.source_id;
    let visible = context.visible;
    let at_ms = context.at_ms;
    let Completion {
        maintained_targets,
        condition_turn,
        x,
        y,
    } = completion;
    let maintained =
        crate::maintained::start(work, source, &action, &maintained_targets, at_ms, rng)?;
    emit(work, events, maintained);
    if let (Some(condition), Some((combat, turn, round))) = (&action.turn_condition, condition_turn)
    {
        if work
            .effects
            .values()
            .filter(|e| e.token == source_id)
            .count()
            >= MAX_EFFECTS_PER_TOKEN
        {
            return Err(invalid());
        }
        let effect = TokenEffectDto {
            id: EffectId(crate::chat::message_id(rng).0),
            token: source_id,
            label: action.label.get("en").to_owned(),
            condition: Some(condition.clone()),
            resource: None,
            dice: None,
            heal: false,
            reveal: action.turn_reveal.clone(),
            duration: EffectDuration::TurnEnd {
                combat,
                turn,
                round,
            },
            version: Version::INITIAL,
        };
        emit(work, events, vec![Event::TokenEffectApplied { effect }]);
    }
    work.plugin_runtime
        .visuals
        .retain(|v| at_ms.saturating_sub(v.at_ms) < 5000);
    work.plugin_runtime.visuals.push(ActionPresentation {
        source: source_id,
        map: source.map_id,
        label: action.label,
        x,
        y,
        radius_cells: action.radius_cells.unwrap_or(0),
        visual: action.visual,
        at_ms,
    });
    if work.plugin_runtime.visuals.len() > 20 {
        work.plugin_runtime.visuals.remove(0);
    }
    if !visible.tokens.contains(&source.id) {
        for event in &mut *events {
            if let Event::ChatMessagePosted { message } = event {
                message.visibility = ChatVisibility::Gm;
            }
        }
    }
    events.push(runtime_event(work));
    Ok(())
}
