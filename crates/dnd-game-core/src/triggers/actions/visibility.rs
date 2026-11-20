//! Reveal scene entities to players with their usual optimistic version increment.
use crate::GameState;
use crate::apply::bump;
use dnd_protocol::{BoardVisibility, Event, JournalVisibility, RevealTarget};

/// Shows `target` to players; nothing if it is already shown or gone.
pub(super) fn reveal(work: &GameState, target: RevealTarget) -> Vec<Event> {
    let event = match target {
        RevealTarget::Node { id } => work
            .board_nodes
            .get(&id)
            .filter(|n| n.visibility != BoardVisibility::Players)
            .and_then(|n| {
                let mut node = n.clone();
                node.visibility = BoardVisibility::Players;
                node.version = bump(node.version).ok()?;
                Some(Event::BoardNodeUpdated { node })
            }),
        RevealTarget::Board { id } => work
            .boards
            .get(&id)
            .filter(|b| !b.visible_to_players)
            .and_then(|b| {
                let mut board = b.clone();
                board.visible_to_players = true;
                board.version = bump(board.version).ok()?;
                Some(Event::BoardUpdated { board })
            }),
        RevealTarget::Map { id } => work
            .maps
            .get(&id)
            .filter(|m| !m.visible_to_players)
            .and_then(|m| {
                let mut map = m.clone();
                map.visible_to_players = true;
                map.version = bump(map.version).ok()?;
                Some(Event::MapUpdated { map })
            }),
        RevealTarget::Journal { id } => work
            .journal
            .get(&id)
            .filter(|e| e.visibility != JournalVisibility::Players)
            .and_then(|e| {
                let mut entry = e.clone();
                entry.visibility = JournalVisibility::Players;
                entry.version = bump(entry.version).ok()?;
                Some(Event::JournalEntryUpdated { entry })
            }),
        RevealTarget::Token { id } => work.tokens.get(&id).filter(|t| !t.visible).and_then(|t| {
            let mut token = t.clone();
            token.visible = true;
            token.version = bump(token.version).ok()?;
            Some(Event::TokenUpdated { token })
        }),
    };
    event.into_iter().collect()
}
