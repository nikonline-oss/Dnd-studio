//! Maintain trigger/map cards in the same transaction as trigger definition edits.
use super::scope::effective_maps;
use crate::chat::message_id;
use crate::evolve::evolve;
use crate::{GameRng, GameState};
use dnd_protocol::{BoardVisibility, Event, Intent, RejectReason, Version};

/// Binding visuals are part of the same transaction as edits/placing a trigger card.
/// Edges between trigger and map cards express bindings; map cards themselves are never removed.
pub(crate) fn sync_board_bindings(
    state: &GameState,
    intent: &Intent,
    events: &[Event],
    rng: &mut dyn GameRng,
) -> Result<Vec<Event>, RejectReason> {
    use dnd_protocol::{
        BoardEdgeDto, BoardEdgeId, BoardLink, BoardNodeContent, BoardNodeDto, BoardNodeId,
        MAX_BOARD_COORD, MAX_BOARD_EDGES, MAX_BOARD_NODES,
    };
    let trigger_id = match intent {
        Intent::CreateTrigger { id, .. } | Intent::UpdateTrigger { id, .. } => *id,
        Intent::CreateBoardNode {
            content: BoardNodeContent::Trigger { id },
            ..
        }
        | Intent::UpdateBoardNode {
            content: Some(BoardNodeContent::Trigger { id }),
            ..
        } => *id,
        _ => return Ok(Vec::new()),
    };
    let mut work = state.clone();
    for event in events {
        evolve(&mut work, event);
    }
    let Some(trigger) = work.triggers.get(&trigger_id) else {
        return Ok(Vec::new());
    };
    let maps = effective_maps(&work, &trigger.definition);
    let cards: Vec<_> = work
        .board_nodes
        .values()
        .filter(|n| matches!(n.content, BoardNodeContent::Trigger { id } if id == trigger_id))
        .cloned()
        .collect();
    let mut out = Vec::new();
    let fresh = |work: &GameState, rng: &mut dyn GameRng| {
        // Bounded retries also handle deterministic test RNGs which repeat IDs across intents.
        for _ in 0..4096 {
            let id = message_id(rng).0;
            if !crate::apply::id_in_use(work, id) {
                return Ok(id);
            }
        }
        Err(RejectReason::invalid("board_id"))
    };
    let emit = |work: &mut GameState, out: &mut Vec<Event>, event: Event| {
        evolve(work, &event);
        out.push(event);
    };
    for card in cards {
        let removed: Vec<_> = work.board_edges.values().filter(|e| e.from == card.id || e.to == card.id).filter(|e| {
            let other = if e.from == card.id { e.to } else { e.from };
            work.board_nodes.get(&other).is_some_and(|n| matches!(n.content, BoardNodeContent::Link { target: BoardLink::Map { id } } if !maps.contains(&id)))
        }).map(|e| e.id).collect();
        for id in removed {
            emit(&mut work, &mut out, Event::BoardEdgeDeleted { id });
        }
        for (index, map_id) in maps.iter().enumerate() {
            if !work.maps.contains_key(map_id) {
                continue;
            }
            let existing = work.board_nodes.values().find(|n| n.board_id == card.board_id && matches!(n.content, BoardNodeContent::Link { target: BoardLink::Map { id } } if id == *map_id)).map(|n| n.id);
            let map_card = if let Some(id) = existing {
                id
            } else {
                if work
                    .board_nodes
                    .values()
                    .filter(|n| n.board_id == card.board_id)
                    .count()
                    >= MAX_BOARD_NODES
                {
                    return Err(RejectReason::invalid("board_id"));
                }
                let id = BoardNodeId(fresh(&work, rng)?);
                emit(
                    &mut work,
                    &mut out,
                    Event::BoardNodeCreated {
                        node: BoardNodeDto {
                            id,
                            board_id: card.board_id,
                            content: BoardNodeContent::Link {
                                target: BoardLink::Map { id: *map_id },
                            },
                            x: card
                                .x
                                .saturating_add(card.width)
                                .saturating_add(640)
                                .clamp(-MAX_BOARD_COORD, MAX_BOARD_COORD),
                            y: card
                                .y
                                .saturating_add((index as i64).saturating_mul(2560))
                                .clamp(-MAX_BOARD_COORD, MAX_BOARD_COORD),
                            width: 3200,
                            height: 1920,
                            visibility: BoardVisibility::Gm,
                            version: Version::INITIAL,
                        },
                    },
                );
                id
            };
            if work.board_edges.values().any(|e| {
                (e.from == card.id && e.to == map_card) || (e.to == card.id && e.from == map_card)
            }) {
                continue;
            }
            if work
                .board_edges
                .values()
                .filter(|e| e.board_id == card.board_id)
                .count()
                >= MAX_BOARD_EDGES
            {
                return Err(RejectReason::invalid("board_id"));
            }
            let id = BoardEdgeId(fresh(&work, rng)?);
            emit(
                &mut work,
                &mut out,
                Event::BoardEdgeCreated {
                    edge: BoardEdgeDto {
                        id,
                        board_id: card.board_id,
                        from: card.id,
                        to: map_card,
                        label: String::new(),
                        directed: true,
                        visibility: BoardVisibility::Gm,
                        version: Version::INITIAL,
                    },
                },
            );
        }
    }
    Ok(out)
}
