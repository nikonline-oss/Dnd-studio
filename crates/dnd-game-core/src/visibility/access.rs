//! Visible IDs and board-granted map access in one immutable state.

use std::collections::BTreeSet;

use dnd_protocol::{
    AssetId, BoardEdgeId, BoardId, BoardLink, BoardNodeContent, BoardNodeId, BoardVisibility,
    CharacterId, CharacterKind, CharacterStatus, CombatId, CombatantId, EffectId, JournalEntryId,
    JournalFolderId, JournalVisibility, MapId, TokenId, TokenLayer,
};

use super::{journal_pictures, journal_playlists};
use crate::state::GameState;
/// Effective visibility, without changing the map's explicit flag (ADR-0024).
pub(crate) fn map_visible_to_players(state: &GameState, id: &MapId) -> bool {
    state.maps.get(id).is_some_and(|map| {
        map.visible_to_players
            || state.board_nodes.values().any(|node| {
                node.visibility == BoardVisibility::Players
                    && matches!(node.content, BoardNodeContent::Link {
                        target: BoardLink::Map { id: target },
                    } if target == *id)
                    && state
                        .boards
                        .get(&node.board_id)
                        .is_some_and(|board| board.visible_to_players)
            })
    })
}

/// Ids visible to players in one state.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct PlayersSee {
    pub playlists: BTreeSet<dnd_protocol::PlaylistId>,
    pub maps: BTreeSet<MapId>,
    pub tokens: BTreeSet<TokenId>,
    pub entries: BTreeSet<JournalEntryId>,
    pub folders: BTreeSet<JournalFolderId>,
    pub assets: BTreeSet<AssetId>,
    pub combats: BTreeSet<CombatId>,
    pub combatants: BTreeSet<CombatantId>,
    pub boards: BTreeSet<BoardId>,
    pub board_nodes: BTreeSet<BoardNodeId>,
    pub board_edges: BTreeSet<BoardEdgeId>,
    /// Characters players may know about (ADR-0049): active PCs and anyone attached to a visible
    /// token, combatant or board card. Their sheets are still reduced to the public fields.
    pub characters: BTreeSet<CharacterId>,
    /// Effects ride on their token's visibility (ADR-0024).
    pub effects: BTreeSet<EffectId>,
}

impl PlayersSee {
    #[must_use]
    pub fn of(state: &GameState) -> Self {
        let maps: BTreeSet<_> = state
            .maps
            .values()
            .filter(|m| map_visible_to_players(state, &m.id))
            .map(|m| m.id)
            .collect();
        let tokens: BTreeSet<_> = state
            .tokens
            .values()
            .filter(|t| t.visible && t.layer != TokenLayer::Gm && maps.contains(&t.map_id))
            .map(|t| t.id)
            .collect();
        let effects: BTreeSet<_> = state
            .effects
            .values()
            .filter(|e| tokens.contains(&e.token))
            .map(|e| e.id)
            .collect();
        let entries: BTreeSet<_> = state
            .journal
            .values()
            .filter(|e| e.visibility == JournalVisibility::Players)
            .map(|e| e.id)
            .collect();
        let mut folders = BTreeSet::new();
        for entry in entries.iter().filter_map(|id| state.journal.get(id)) {
            let mut next = entry.folder_id;
            // `insert` returning false also stops a (never expected) cycle.
            while let Some(id) = next {
                if !folders.insert(id) {
                    break;
                }
                next = state.journal_folders.get(&id).and_then(|f| f.parent);
            }
        }
        let boards: BTreeSet<_> = state
            .boards
            .values()
            .filter(|b| b.visible_to_players)
            .map(|b| b.id)
            .collect();
        let board_nodes: BTreeSet<_> = state
            .board_nodes
            .values()
            .filter(|n| {
                n.visibility == BoardVisibility::Players
                    && boards.contains(&n.board_id)
                    && !matches!(n.content, BoardNodeContent::Trigger { .. })
            })
            .map(|n| n.id)
            .collect();
        let board_edges = state
            .board_edges
            .values()
            .filter(|e| {
                e.visibility == BoardVisibility::Players
                    && board_nodes.contains(&e.from)
                    && board_nodes.contains(&e.to)
            })
            .map(|e| e.id)
            .collect();
        let assets = state
            .maps
            .values()
            .filter(|m| maps.contains(&m.id))
            .filter_map(|m| m.background_asset_id)
            .chain(
                state
                    .tokens
                    .values()
                    .filter(|t| tokens.contains(&t.id))
                    .filter_map(|t| t.asset_id),
            )
            .chain(
                state
                    .board_nodes
                    .values()
                    .filter(|n| board_nodes.contains(&n.id))
                    .filter_map(|n| match n.content {
                        BoardNodeContent::Image { asset_id } => Some(asset_id),
                        _ => None,
                    }),
            )
            .chain(
                state
                    .journal
                    .values()
                    .filter(|e| entries.contains(&e.id))
                    .flat_map(|e| journal_pictures(&e.markdown)),
            )
            // The image shown to the table must reach players even if no visible map uses it.
            .chain(state.presented_image.iter().map(|p| p.asset_id))
            .collect();
        let combats: BTreeSet<_> = state
            .combats
            .values()
            .filter(|c| maps.contains(&c.map_id))
            .map(|c| c.id)
            .collect();
        let combatants: BTreeSet<_> = state
            .combatants
            .values()
            .filter(|c| {
                combats.contains(&c.combat_id) && c.token_id.is_none_or(|t| tokens.contains(&t))
            })
            .map(|c| c.id)
            .collect();
        let linked: BTreeSet<_> = state
            .tokens
            .values()
            .filter(|t| tokens.contains(&t.id))
            .filter_map(|t| t.character_id)
            .chain(
                state
                    .combatants
                    .values()
                    .filter(|c| combatants.contains(&c.id))
                    .filter_map(|c| c.character_id),
            )
            .chain(state.board_nodes.values().filter_map(|node| {
                if !board_nodes.contains(&node.id) {
                    return None;
                }
                match &node.content {
                    BoardNodeContent::Link {
                        target: BoardLink::Character { id },
                    } => Some(*id),
                    _ => None,
                }
            }))
            .collect();
        let characters = state
            .characters
            .values()
            .filter(|c| {
                linked.contains(&c.id)
                    || (c.kind == CharacterKind::Pc && c.status == CharacterStatus::Active)
            })
            .map(|c| c.id)
            .collect();
        Self {
            playlists: state
                .journal
                .values()
                .filter(|e| entries.contains(&e.id))
                .flat_map(|e| journal_playlists(&e.markdown))
                .filter(|id| state.playlists.contains_key(id))
                .collect(),
            maps,
            tokens,
            effects,
            entries,
            folders,
            assets,
            combats,
            combatants,
            boards,
            board_nodes,
            board_edges,
            characters,
        }
    }
}
