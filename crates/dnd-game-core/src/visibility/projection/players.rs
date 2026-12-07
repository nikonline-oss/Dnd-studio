//! The common players projection clears private runtime and library metadata.

use super::super::{PlayersSee, public_character};
use super::token::apply_public_token;
use crate::state::GameState;
/// The players' copy of `state` (see the module docs).
#[must_use]
pub fn players_state(state: &GameState) -> GameState {
    let see = PlayersSee::of(state);
    let mut view = state.clone();
    view.maps.retain(|id, _| see.maps.contains(id));
    // Player-facing flags describe effective access, including board links. Authority and GM
    // snapshots keep the explicit flag; clients need not reconstruct server visibility rules.
    for map in view.maps.values_mut() {
        map.visible_to_players = true;
    }
    view.tokens.retain(|id, _| see.tokens.contains(id));
    // The inspector override is GM bookkeeping; players get resolved fields (ADR-0061). A hidden
    // picture leaves the token drawn by its initial (ADR-0063).
    for token in view.tokens.values_mut() {
        apply_public_token(state, token);
    }
    // Characters keep their identity for token and combatant references, but their sheets are
    // reduced to the fields the system marks public (ADR-0049).
    view.characters = std::mem::take(&mut view.characters)
        .into_iter()
        .filter(|(id, _)| see.characters.contains(id))
        .map(|(id, character)| (id, public_character(state, &character)))
        .collect();
    view.journal.retain(|id, _| see.entries.contains(id));
    view.journal_folders
        .retain(|id, _| see.folders.contains(id));
    view.assets.retain(|id, _| see.assets.contains(id));
    view.fog.retain(|id, _| see.maps.contains(id));
    view.combats.retain(|id, _| see.combats.contains(id));
    view.combatants.retain(|id, _| see.combatants.contains(id));
    view.boards.retain(|id, _| see.boards.contains(id));
    view.board_nodes
        .retain(|id, _| see.board_nodes.contains(id));
    view.board_edges
        .retain(|id, _| see.board_edges.contains(id));
    view.effects.retain(|id, _| see.effects.contains(id));
    view.items.retain(|_, i| i.visible_to_players);
    view.zones.clear();
    view.triggers.clear();
    // Ownership is recipient-specific; the common players projection must never disclose requests.
    view.roll_requests.clear();
    view.plugin_runtime = Default::default();
    view.plugin_store.clear();
    view.library_folders.clear();
    view.playlists.retain(|id, _| see.playlists.contains(id));
    for playlist in view.playlists.values_mut() {
        playlist.folder_id = None;
    }
    for asset in view.assets.values_mut() {
        asset.folder_id = None;
    }
    view
}
