//! Snapshot coordinator: base view, inspector/chat, person data and player-only runtime.

use dnd_protocol::{ChatMessageDto, Role, Seq, Snapshot, TokenField, TokenInspectorView};

use crate::state::GameState;

use super::{Viewer, chat_visible_to_players, players_state, token_fields};

mod personal;
mod runtime;

/// What one recipient receives on connect: the state filtered for the role and, when the user is
/// known, for that person (ADR-0022, ADR-0049, ADR-0054). Every wire snapshot goes through here.
pub fn personal_snapshot<'a>(
    state: &GameState,
    viewer: Viewer,
    seq: Seq,
    chat: impl IntoIterator<Item = &'a ChatMessageDto>,
) -> Snapshot {
    let everything = viewer.sees_everything();
    let mut snapshot = if everything {
        state.to_snapshot(seq)
    } else {
        players_state(state).to_snapshot(seq)
    };
    // The resolved inspector rows ride with the snapshot, per recipient (ADR-0061).
    snapshot.token_inspector = if everything {
        snapshot
            .tokens
            .iter()
            .map(|token| TokenInspectorView {
                token: token.id,
                fields: TokenField::ALL.to_vec(),
            })
            .collect()
    } else {
        snapshot
            .tokens
            .iter()
            .map(|token| TokenInspectorView {
                token: token.id,
                fields: state
                    .tokens
                    .get(&token.id)
                    .map(|full| token_fields(state, full, viewer))
                    .unwrap_or_default(),
            })
            .collect()
    };
    snapshot.chat = chat
        .into_iter()
        .filter(|m| everything || chat_visible_to_players(m))
        .cloned()
        .collect();
    let Some(user) = viewer.user() else {
        // No specific person: the role-level projection stands, nothing owner-specific is added.
        return snapshot;
    };
    if !everything {
        personal::characters_and_rules(&mut snapshot, state, viewer);
    }

    if viewer.role() != Role::Player {
        return snapshot;
    }
    personal::player_data(&mut snapshot, state, user);
    snapshot
}

/// The role-level view: what a player or spectator receives when no person is known.
#[must_use]
pub fn snapshot_for<'a>(
    role: Role,
    state: &GameState,
    seq: Seq,
    chat: impl IntoIterator<Item = &'a ChatMessageDto>,
) -> Snapshot {
    personal_snapshot(state, Viewer::of(role, None), seq, chat)
}

/// The view of one person: owner-specific sheets, requests and runtime.
pub fn snapshot_for_user<'a>(
    role: Role,
    user: dnd_protocol::UserId,
    state: &GameState,
    seq: Seq,
    chat: impl IntoIterator<Item = &'a ChatMessageDto>,
) -> Snapshot {
    personal_snapshot(state, Viewer::of(role, Some(user)), seq, chat)
}
