//! Public event payloads preserve their existing family-specific projections.

use dnd_protocol::Event;

use super::super::{public_character, public_token};
use crate::state::GameState;
pub(super) fn public_event(after: &GameState, event: &Event) -> Event {
    match event {
        Event::PlaylistCreated { playlist } => {
            let mut playlist = playlist.clone();
            playlist.folder_id = None;
            Event::PlaylistCreated { playlist }
        }
        Event::PlaylistUpdated { playlist } => {
            let mut playlist = playlist.clone();
            playlist.folder_id = None;
            Event::PlaylistUpdated { playlist }
        }
        Event::MapCreated { map } => {
            let mut map = map.clone();
            map.visible_to_players = true;
            Event::MapCreated { map }
        }
        Event::MapUpdated { map } => {
            let mut map = map.clone();
            map.visible_to_players = true;
            Event::MapUpdated { map }
        }
        Event::TokenCreated { token } => Event::TokenCreated {
            token: public_token(after, token),
        },
        Event::TokenUpdated { token } => Event::TokenUpdated {
            token: public_token(after, token),
        },
        Event::CharacterCreated { character } => Event::CharacterCreated {
            character: public_character(after, character),
        },
        Event::CharacterUpdated { character } => Event::CharacterUpdated {
            character: public_character(after, character),
        },
        _ => event.clone(),
    }
}
