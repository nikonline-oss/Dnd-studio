//! Event visibility preserves post-batch lookup and pre-batch deletion fallback.

use dnd_protocol::Event;

use super::super::{PlayersSee, chat_visible_to_players};
use crate::state::GameState;
pub(super) fn visible(
    after: &GameState,
    was: &PlayersSee,
    now: &PlayersSee,
    event: &Event,
) -> bool {
    let shown = |now_has: bool, now_sees: bool, was_sees: bool| {
        if now_has { now_sees } else { was_sees }
    };
    match event {
                        Event::MapCreated { map } | Event::MapUpdated { map } => shown(
                            after.maps.contains_key(&map.id),
                            now.maps.contains(&map.id),
                            was.maps.contains(&map.id),
                        ),
                        Event::MapDeleted { id } => was.maps.contains(id),
                        Event::FogApplied { map_id, .. } | Event::FogReset { map_id, .. } => shown(
                            after.maps.contains_key(map_id),
                            now.maps.contains(map_id),
                            was.maps.contains(map_id),
                        ),
                        Event::TokenCreated { token } | Event::TokenUpdated { token } => shown(
                            after.tokens.contains_key(&token.id),
                            now.tokens.contains(&token.id),
                            was.tokens.contains(&token.id),
                        ),
                        Event::TokenMoved { id, .. } => shown(
                            after.tokens.contains_key(id),
                            now.tokens.contains(id),
                            was.tokens.contains(id),
                        ),
                        Event::TokenDeleted { id } => was.tokens.contains(id),
                        Event::JournalEntryCreated { entry }
                        | Event::JournalEntryUpdated { entry } => shown(
                            after.journal.contains_key(&entry.id),
                            now.entries.contains(&entry.id),
                            was.entries.contains(&entry.id),
                        ),
                        Event::JournalEntryDeleted { id } => was.entries.contains(id),
                        Event::JournalFolderCreated { folder }
                        | Event::JournalFolderUpdated { folder } => shown(
                            after.journal_folders.contains_key(&folder.id),
                            now.folders.contains(&folder.id),
                            was.folders.contains(&folder.id),
                        ),
                        Event::JournalFolderDeleted { id } => was.folders.contains(id),
                        Event::AssetRegistered { asset } => shown(
                            after.assets.contains_key(&asset.id),
                            now.assets.contains(&asset.id),
                            was.assets.contains(&asset.id),
                        ),
                        Event::CombatStarted { combat } | Event::CombatUpdated { combat } => shown(
                            after.combats.contains_key(&combat.id),
                            now.combats.contains(&combat.id),
                            was.combats.contains(&combat.id),
                        ),
                        Event::CombatEnded { id } => was.combats.contains(id),
                        Event::CombatantAdded { combatant }
                        | Event::CombatantUpdated { combatant } => shown(
                            after.combatants.contains_key(&combatant.id),
                            now.combatants.contains(&combatant.id),
                            was.combatants.contains(&combatant.id),
                        ),
                        Event::CombatantRemoved { id } => was.combatants.contains(id),
                        Event::BoardCreated { board } | Event::BoardUpdated { board } => shown(
                            after.boards.contains_key(&board.id),
                            now.boards.contains(&board.id),
                            was.boards.contains(&board.id),
                        ),
                        Event::BoardDeleted { id } => was.boards.contains(id),
                        Event::BoardNodeCreated { node } | Event::BoardNodeUpdated { node } => {
                            shown(
                                after.board_nodes.contains_key(&node.id),
                                now.board_nodes.contains(&node.id),
                                was.board_nodes.contains(&node.id),
                            )
                        }
                        Event::BoardNodeMoved { id, .. } => shown(
                            after.board_nodes.contains_key(id),
                            now.board_nodes.contains(id),
                            was.board_nodes.contains(id),
                        ),
                        Event::BoardNodeDeleted { id } => was.board_nodes.contains(id),
                        Event::BoardEdgeCreated { edge } | Event::BoardEdgeUpdated { edge } => {
                            shown(
                                after.board_edges.contains_key(&edge.id),
                                now.board_edges.contains(&edge.id),
                                was.board_edges.contains(&edge.id),
                            )
                        }
                        Event::BoardEdgeDeleted { id } => was.board_edges.contains(id),
                        Event::TokenEffectApplied { effect }
                        | Event::TokenEffectUpdated { effect } => shown(
                            after.effects.contains_key(&effect.id),
                            now.effects.contains(&effect.id),
                            was.effects.contains(&effect.id),
                        ),
                        Event::TokenEffectRemoved { id, .. } => was.effects.contains(id),
                        // The connection adds back only this recipient's private requests.
                        Event::RulesViewUpdated { .. } | Event::ItemCreated { .. } | Event::ItemUpdated { .. } | Event::ItemDeleted { .. } | Event::PluginRuntimeUpdated { .. } | Event::RollRequested { .. } | Event::RollRequestUpdated { .. } => false,
                        // Zones are the GM's tool (ADR-0024).
                        Event::ZoneCreated { .. }
                        | Event::ZoneUpdated { .. }
                        | Event::ZoneDeleted { .. }
                        | Event::TriggerCreated { .. }
                        | Event::TriggerUpdated { .. }
                        | Event::TriggerDeleted { .. }
                        | Event::TriggerFired { .. }
                        // Libraries are the GM's (ADR-0026).
                        | Event::LibraryFolderCreated { .. }
                        | Event::LibraryFolderUpdated { .. }
                        | Event::LibraryFolderDeleted { .. } => false,
                        Event::AssetUpdated { asset } => shown(
                            after.assets.contains_key(&asset.id),
                            now.assets.contains(&asset.id),
                            was.assets.contains(&asset.id),
                        ),
                        Event::PlaylistCreated { playlist } | Event::PlaylistUpdated { playlist } => now.playlists.contains(&playlist.id),
                        Event::PlaylistDeleted { id } => was.playlists.contains(id),
                        Event::ChatMessagePosted { message } => chat_visible_to_players(message),
                        Event::CharacterCreated { character }
                        | Event::CharacterUpdated { character } => shown(
                            after.characters.contains_key(&character.id),
                            now.characters.contains(&character.id),
                            was.characters.contains(&character.id),
                        ),
                        // Deletion carries only an id, and an owner must learn that their hidden
                        // draft is gone; sending it to everyone reveals no character data.
                        Event::CharacterDeleted { .. } => true,
                        // Everyone must see which image the table shows (ADR-0035).
                        Event::ImagePresentationChanged { .. }
                        | Event::GameTimeAdvanced { .. }
                        | Event::CampaignMetaUpdated { .. }
                        | Event::UserJoined { .. }
                        // Rules are the same for everyone.
                        | Event::PluginInstalled { .. }
                        | Event::PluginUninstalled { .. }
                        | Event::SystemPluginSet { .. }
                        // Everyone hears the table's sounds.
                        | Event::SoundPlayed { .. }
                        | Event::SoundStopped { .. }
                        | Event::Redacted => true,
                        // The reason names what the recipient may not see, so the audit event
                        // stays GM-side; a player receives a redacted placeholder instead.
                        | Event::EventVoided { .. } => false,
                        // Closing a scene changes no visible state; it only moves the undo window.
                        | Event::SceneEnded { .. } => true,
                        // A plugin's store rows and journal records are the GM's working data: the
                        // payload is opaque and can name what players may not see (ADR-0075).
                        | Event::PluginStoreChanged { .. }
                        | Event::PluginJournalRecorded { .. }
                        | Event::PluginDiceRolled { .. } => false,
                    }
}
