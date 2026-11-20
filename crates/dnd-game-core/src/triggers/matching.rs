//! Select eligible firings from the authoritative before/after state, in stable order.
use super::{
    Firing, condition_holds,
    runtime::run,
    scope::{available, effective_maps},
};
use crate::evolve::evolve;
use crate::plugins::inventory_names;
use crate::{GameRng, GameState};
use dnd_protocol::{
    CharacterId, Event, Intent, MAX_TRIGGERS_PER_INTENT, TokenId, TriggerEvent, TriggerId,
};
use std::collections::BTreeMap;

/// The events of the triggers that `events` (the intent's own) set off, in trigger order.
pub(crate) fn react(
    before: &GameState,
    intent: &Intent,
    events: &[Event],
    ts_ms: i64,
    rng: &mut dyn GameRng,
) -> Vec<Event> {
    let armed = |kind: fn(&TriggerEvent) -> bool| {
        before
            .triggers
            .values()
            .any(|t| t.definition.enabled && kind(&t.definition.event))
    };
    let roll = match intent {
        Intent::RollDice {
            character_id: Some(character),
            roll: Some(roll),
            ..
        } => Some((*character, roll.as_str())),
        _ => None,
    };
    let moves = events.iter().any(|e| matches!(e, Event::TokenMoved { .. }));
    let items = events
        .iter()
        .any(|e| matches!(e, Event::CharacterUpdated { .. }));
    let wanted = (roll.is_some() && armed(|e| matches!(e, TriggerEvent::RollInZone { .. })))
        || (moves && armed(|e| matches!(e, TriggerEvent::TokenEnteredZone { .. })))
        || (items && armed(|e| matches!(e, TriggerEvent::ItemReceived { .. })));
    if !wanted {
        return Vec::new();
    }

    let mut after = before.clone();
    for event in events {
        evolve(&mut after, event);
    }
    let firings = matches(before, &after, roll, events);
    let mut work = after;
    let mut out = Vec::new();
    for (id, firing) in firings.into_iter().take(MAX_TRIGGERS_PER_INTENT) {
        out.extend(run(&mut work, id, &firing, ts_ms, rng));
    }
    out
}

/// The triggers `events` set off, with who set them off.
fn matches(
    before: &GameState,
    after: &GameState,
    roll: Option<(CharacterId, &str)>,
    events: &[Event],
) -> Vec<(TriggerId, Firing)> {
    let mut found = Vec::new();
    let total = events.iter().find_map(|e| match e {
        Event::ChatMessagePosted { message } => message.roll.as_ref().map(|r| r.total),
        _ => None,
    });
    for trigger in after.triggers.values() {
        let def = &trigger.definition;
        if !def.enabled {
            continue;
        }
        let scope = effective_maps(after, def);
        let allowed = |token: TokenId| def.tokens.is_empty() || def.tokens.contains(&token);
        let mut candidates = Vec::new();
        match &def.event {
            TriggerEvent::RollInZone { zone, rolls } => {
                let Some((character, roll)) = roll else {
                    continue;
                };
                if !rolls.is_empty() && !rolls.iter().any(|r| r == roll) {
                    continue;
                }
                let Some(anchor) = after.zones.get(zone) else {
                    continue;
                };
                for zone in after
                    .zones
                    .values()
                    .filter(|z| scope.contains(&z.map_id) && z.name.trim() == anchor.name.trim())
                {
                    if let Some(token) = after.tokens_on(zone.map_id).find(|t| {
                        t.character_id == Some(character)
                            && allowed(t.id)
                            && zone.shape.contains(t.x, t.y)
                    }) {
                        candidates.push(Firing {
                            character: Some(character),
                            token: Some(token.id),
                            total,
                            map_id: Some(zone.map_id),
                        });
                    }
                }
            }
            TriggerEvent::TokenEnteredZone { zone } => {
                let Some(anchor) = after.zones.get(zone) else {
                    continue;
                };
                for event in events {
                    let Event::TokenMoved { id, x, y } = event else {
                        continue;
                    };
                    let (Some(token), Some(was)) = (after.tokens.get(id), before.tokens.get(id))
                    else {
                        continue;
                    };
                    if !scope.contains(&token.map_id)
                        || !allowed(*id)
                        || (def.tokens.is_empty() && token.character_id.is_none())
                    {
                        continue;
                    }
                    // A logical named zone may have several shapes on the same map.
                    let named: Vec<_> = after
                        .zones
                        .values()
                        .filter(|z| z.map_id == token.map_id && z.name.trim() == anchor.name.trim())
                        .collect();
                    if named.iter().any(|z| z.shape.contains(*x, *y))
                        && !named.iter().any(|z| z.shape.contains(was.x, was.y))
                    {
                        candidates.push(Firing {
                            character: token.character_id,
                            token: Some(*id),
                            total: None,
                            map_id: Some(token.map_id),
                        });
                    }
                }
            }
            TriggerEvent::ItemReceived { name } => {
                let Some(rules) = after.rules() else {
                    continue;
                };
                for event in events {
                    let Event::CharacterUpdated { character } = event else {
                        continue;
                    };
                    let old = before
                        .characters
                        .get(&character.id)
                        .map(|c| inventory_names(rules, &c.sheet_json))
                        .unwrap_or_default();
                    let new = inventory_names(rules, &character.sheet_json);
                    let count = |names: &[String]| {
                        names
                            .iter()
                            .filter(|n| n.to_lowercase() == name.to_lowercase())
                            .count()
                    };
                    if count(&new) <= count(&old) {
                        continue;
                    }
                    if scope.is_empty() {
                        let token = after
                            .tokens
                            .values()
                            .find(|t| t.character_id == Some(character.id) && allowed(t.id))
                            .map(|t| t.id);
                        if !def.tokens.is_empty() && token.is_none() {
                            continue;
                        }
                        candidates.push(Firing {
                            character: Some(character.id),
                            token,
                            total: None,
                            map_id: None,
                        });
                    } else {
                        for token in after.tokens.values().filter(|t| {
                            t.character_id == Some(character.id)
                                && scope.contains(&t.map_id)
                                && allowed(t.id)
                        }) {
                            candidates.push(Firing {
                                character: Some(character.id),
                                token: Some(token.id),
                                total: None,
                                map_id: Some(token.map_id),
                            });
                        }
                    }
                }
            }
            TriggerEvent::Manual => {}
        }
        let mut seen = Vec::new();
        for firing in candidates {
            if !seen.contains(&firing.map_id)
                && available(trigger, firing.map_id)
                && condition_holds(after, def.condition.as_deref(), &firing, &BTreeMap::new())
            {
                seen.push(firing.map_id);
                found.push((trigger.id, firing));
            }
        }
    }
    found
}
