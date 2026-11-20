//! Reasons requiring a snapshot, before the cheap path and after indexing.

use std::collections::BTreeSet;

use dnd_protocol::{Event, EventBatch, Role};

use super::super::{PlayersSee, Viewer, token_fields};
use crate::state::GameState;
pub(super) fn before_fast_path(before: &GameState, after: &GameState, batch: &EventBatch) -> bool {
    // Inspector rows are per recipient and do not travel in a batch (ADR-0061): a new visible
    // token, a changed policy or a changed override needs a fresh snapshot.
    if batch.events.iter().any(|e| {
        matches!(
            e,
            Event::CampaignMetaUpdated { .. }
                | Event::TokenCreated { .. }
                | Event::TokenUpdated { .. }
                | Event::TokenEffectApplied { .. }
                | Event::TokenEffectUpdated { .. }
                | Event::TokenEffectRemoved { .. }
        )
    }) && inspector_rows_changed(before, after, batch)
    {
        return true;
    }
    if batch.events.iter().any(|e| {
        matches!(
            e,
            Event::PluginRuntimeUpdated { .. }
                | Event::RulesViewUpdated { .. }
                | Event::ItemCreated { .. }
                | Event::ItemUpdated { .. }
                | Event::ItemDeleted { .. }
                | Event::SystemPluginSet { .. }
        )
    }) || batch.events.iter().any(|e| match e {
        // Replacing or removing the system changes which sheet fields are public (ADR-0049).
        Event::PluginInstalled { plugin } => {
            after.system_plugin.as_deref() == Some(plugin.id.as_str())
        }
        Event::PluginUninstalled { id } => before.system_plugin.as_deref() == Some(id.as_str()),
        _ => false,
    }) {
        return true;
    }
    if (!before.plugin_runtime.saves.is_empty()
        || !before.plugin_runtime.movements.is_empty()
        || !before.plugin_runtime.maintained.is_empty()
        || !before.plugin_runtime.action_stacks.is_empty())
        && batch.events.iter().any(|e| {
            matches!(
                e,
                Event::CharacterUpdated { .. } | Event::TokenUpdated { .. }
            )
        })
    {
        return true;
    }
    if before.roll_requests.values().any(|r| {
        before.characters.get(&r.character).and_then(|c| c.owner)
            != after.characters.get(&r.character).and_then(|c| c.owner)
    }) {
        return true;
    }
    false
}

pub(super) fn after_index(
    before: &GameState,
    after: &GameState,
    was: &PlayersSee,
    now: &PlayersSee,
) -> bool {
    if flipped(&was.maps, &now.maps, |id| {
        before.maps.contains_key(id) && after.maps.contains_key(id)
    }) || flipped(&was.tokens, &now.tokens, |id| {
        before.tokens.contains_key(id) && after.tokens.contains_key(id)
    }) || flipped(&was.entries, &now.entries, |id| {
        before.journal.contains_key(id) && after.journal.contains_key(id)
    }) || flipped(&was.folders, &now.folders, |id| {
        before.journal_folders.contains_key(id) && after.journal_folders.contains_key(id)
    }) || flipped(&was.assets, &now.assets, |id| {
        before.assets.contains_key(id) && after.assets.contains_key(id)
    }) || flipped(&was.combats, &now.combats, |id| {
        before.combats.contains_key(id) && after.combats.contains_key(id)
    }) || flipped(&was.combatants, &now.combatants, |id| {
        before.combatants.contains_key(id) && after.combatants.contains_key(id)
    }) || flipped(&was.boards, &now.boards, |id| {
        before.boards.contains_key(id) && after.boards.contains_key(id)
    }) || flipped(&was.board_nodes, &now.board_nodes, |id| {
        before.board_nodes.contains_key(id) && after.board_nodes.contains_key(id)
    }) || flipped(&was.board_edges, &now.board_edges, |id| {
        before.board_edges.contains_key(id) && after.board_edges.contains_key(id)
    }) || flipped(&was.characters, &now.characters, |id| {
        before.characters.contains_key(id) && after.characters.contains_key(id)
    }) {
        return true;
    }
    // The full sheet is recipient-specific (ADR-0049), so one shared batch cannot express an
    // ownership change.
    if before.characters.iter().any(|(id, character)| {
        after
            .characters
            .get(id)
            .is_some_and(|next| next.owner != character.owner)
    }) {
        return true;
    }

    false
}

/// Whether the batch changes which inspector fields players see (ADR-0061).
fn inspector_rows_changed(before: &GameState, after: &GameState, batch: &EventBatch) -> bool {
    let see = PlayersSee::of(after);
    if batch.events.iter().any(|e| match e {
        // A token that becomes visible arrives without its rows.
        Event::TokenCreated { token } => see.tokens.contains(&token.id),
        _ => false,
    }) {
        return true;
    }
    if before.campaign.token_inspector != after.campaign.token_inspector {
        return true;
    }
    let viewer = Viewer::of(Role::Player, None);
    before
        .tokens
        .iter()
        // Hidden tokens have no rows, so their overrides do not matter.
        .filter(|(id, _)| see.tokens.contains(*id) && after.tokens.contains_key(id))
        .any(|(id, token)| {
            after.tokens.get(id).is_some_and(|next| {
                token_fields(before, token, viewer) != token_fields(after, next, viewer)
            })
        })
}

/// True when an id present in both states (`in_both`) is in exactly one of the visible sets.
fn flipped<T: Ord>(was: &BTreeSet<T>, now: &BTreeSet<T>, in_both: impl Fn(&T) -> bool) -> bool {
    was.symmetric_difference(now).any(in_both)
}
