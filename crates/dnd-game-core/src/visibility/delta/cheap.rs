//! Filter events known not to change visibility without building PlayersSee.

use dnd_protocol::{BoardVisibility, Event, MapId, TokenId, TokenLayer};

use super::super::{chat_visible_to_players, map_visible_to_players};
use crate::state::GameState;
/// [`super::filter_for_players`] for events that cannot change visibility: decided on the spot.
pub(super) fn cheap_event(after: &GameState, event: &Event) -> Event {
    let token_shown = |id: &TokenId| {
        after.tokens.get(id).is_some_and(|t| {
            t.visible && t.layer != TokenLayer::Gm && map_visible_to_players(after, &t.map_id)
        })
    };
    let map_shown = |id: &MapId| map_visible_to_players(after, id);
    let visible = match event {
        Event::PluginRuntimeUpdated { .. }
        | Event::RollRequested { .. }
        | Event::RollRequestUpdated { .. }
        | Event::PluginStoreChanged { .. }
        | Event::PluginJournalRecorded { .. }
        // The audit names expressions and results the guest chose; it stays GM-side (ADR-0079).
        | Event::PluginDiceRolled { .. } => false,
        Event::TokenMoved { id, .. } => token_shown(id),
        Event::BoardNodeMoved { id, .. } => after.board_nodes.get(id).is_some_and(|n| {
            n.visibility == BoardVisibility::Players
                && after
                    .boards
                    .get(&n.board_id)
                    .is_some_and(|b| b.visible_to_players)
        }),
        Event::ChatMessagePosted { message } => chat_visible_to_players(message),
        Event::FogApplied { map_id, .. } | Event::FogReset { map_id, .. } => map_shown(map_id),
        Event::CombatUpdated { combat } => map_shown(&combat.map_id),
        _ => true,
    };
    if visible {
        event.clone()
    } else {
        Event::Redacted
    }
}
