//! Personal sheets/rules, items and requests retain their separate role gates.

use std::collections::BTreeSet;

use dnd_protocol::{Snapshot, UserId};

use super::super::{PlayersSee, Viewer, public_character};
use crate::state::GameState;
pub(super) fn characters_and_rules(snapshot: &mut Snapshot, state: &GameState, viewer: Viewer) {
    let see = PlayersSee::of(state);
    snapshot.characters = state
        .characters
        .values()
        .filter_map(|character| {
            if viewer.owns(character) {
                Some(character.clone())
            } else {
                see.characters
                    .contains(&character.id)
                    .then(|| public_character(state, character))
            }
        })
        .collect();
    snapshot.rules_view = crate::rules_view::view(state);
    let known: BTreeSet<_> = snapshot.characters.iter().map(|c| c.id).collect();
    snapshot
        .rules_view
        .characters
        .retain(|c| known.contains(&c.character));
    // Action availability is per actor and is computed from the character's own resources
    // (ADR-0049): a recipient gets it only for characters they own, so spectators get none.
    snapshot.rules_view.tokens.retain(|view| {
        snapshot.tokens.iter().any(|v| v.id == view.token)
            && state
                .tokens
                .get(&view.token)
                .and_then(|token| token.character_id)
                .and_then(|id| state.characters.get(&id))
                .is_some_and(|c| viewer.owns(c))
    });
}

pub(super) fn player_data(snapshot: &mut Snapshot, state: &GameState, user: UserId) {
    snapshot.items = state
        .items
        .values()
        .filter(|i| {
            i.visible_to_players
                || i.owner
                    .and_then(|id| state.characters.get(&id))
                    .is_some_and(|c| c.owner == Some(user))
        })
        .cloned()
        .collect();
    snapshot.plugin_runtime = super::runtime::for_user(state, user);
    snapshot.roll_requests = state
        .roll_requests
        .values()
        .filter(|r| {
            state
                .characters
                .get(&r.character)
                .is_some_and(|c| c.owner == Some(user))
        })
        .cloned()
        .collect();
}
