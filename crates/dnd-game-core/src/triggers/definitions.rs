//! Creation/editing and explicit manual firing of trigger definitions.
use super::{
    Firing,
    runtime::run,
    scope::{available, effective_maps},
    validation::valid_definition,
};
use crate::apply::bump;
use crate::{GameRng, GameState};
use dnd_protocol::{Event, Intent, MAX_TRIGGERS, MapId, RejectReason, TriggerDto, Version};

/// Events for a trigger intent; `None` if `intent` is not about triggers.
pub(crate) fn apply(
    state: &GameState,
    intent: &Intent,
    ts_ms: i64,
    rng: &mut dyn GameRng,
) -> Option<Result<Vec<Event>, RejectReason>> {
    let result = match intent {
        Intent::CreateTrigger { id, definition } => (|| {
            if state.triggers.len() >= MAX_TRIGGERS {
                return Err(RejectReason::invalid("id"));
            }
            Ok(vec![Event::TriggerCreated {
                trigger: TriggerDto {
                    id: *id,
                    definition: valid_definition(state, definition)?,
                    fired: false,
                    fired_maps: Vec::new(),
                    version: Version::INITIAL,
                },
            }])
        })(),
        Intent::UpdateTrigger { id, definition } => (|| {
            let mut trigger = state
                .triggers
                .get(id)
                .cloned()
                .ok_or(RejectReason::NotFound)?;
            trigger.definition = valid_definition(state, definition)?;
            // Edited: armed again.
            trigger.fired = false;
            trigger.fired_maps.clear();
            trigger.version = bump(trigger.version)?;
            Ok(vec![Event::TriggerUpdated { trigger }])
        })(),
        Intent::DeleteTrigger { id } => (|| {
            if !state.triggers.contains_key(id) {
                return Err(RejectReason::NotFound);
            }
            let mut events: Vec<_> = state.board_nodes.values()
                .filter(|n| matches!(n.content, dnd_protocol::BoardNodeContent::Trigger { id: target } if target == *id))
                .flat_map(|n| crate::boards::delete_node(state, n.id)).collect();
            events.push(Event::TriggerDeleted { id: *id });
            Ok(events)
        })(),
        Intent::FireTrigger { id, token } => (|| {
            let trigger = state.triggers.get(id).ok_or(RejectReason::NotFound)?;
            if trigger.definition.event != dnd_protocol::TriggerEvent::Manual {
                return Err(RejectReason::invalid("id"));
            }
            let scope = effective_maps(state, &trigger.definition);
            let selected = token
                .map(|id| {
                    state
                        .tokens
                        .get(&id)
                        .ok_or_else(|| RejectReason::invalid("token"))
                })
                .transpose()?;
            if let Some(selected) = selected
                && ((!scope.is_empty() && !scope.contains(&selected.map_id))
                    || (!trigger.definition.tokens.is_empty()
                        && !trigger.definition.tokens.contains(&selected.id)))
            {
                return Err(RejectReason::invalid("token"));
            }
            let maps: Vec<Option<MapId>> = if scope.is_empty() {
                vec![None]
            } else if let Some(selected) = selected {
                vec![Some(selected.map_id)]
            } else {
                scope
                    .into_iter()
                    .filter(|id| state.maps.contains_key(id))
                    .map(Some)
                    .collect()
            };
            let firings: Vec<_> = maps
                .into_iter()
                .filter(|map| available(trigger, *map))
                .map(|map_id| Firing {
                    character: selected.and_then(|t| t.character_id),
                    token: *token,
                    total: None,
                    map_id,
                })
                .collect();
            if firings.is_empty() {
                return Err(RejectReason::invalid("id"));
            }
            let mut work = state.clone();
            Ok(firings
                .iter()
                .flat_map(|firing| run(&mut work, *id, firing, ts_ms, rng))
                .collect())
        })(),
        _ => return None,
    };
    Some(result)
}
