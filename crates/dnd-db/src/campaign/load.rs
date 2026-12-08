//! Compose authoritative state from the concrete storage adapters.

use dnd_game_core::GameState;
use dnd_protocol::Seq;

use super::metadata::{META_SYSTEM_PLUGIN, get_meta};
use super::{CampaignDb, metadata, store};
use crate::error::DbResult;

impl CampaignDb {
    /// Loads the full game state and the last event sequence number.
    pub async fn load_state(&self) -> DbResult<(GameState, Seq)> {
        let mut state = GameState::new("");
        state.campaign = metadata::load(&self.pool).await?;
        for item in store::items::load_items(&self.pool).await? {
            state.items.insert(item.id, item);
        }
        for (map, fog) in store::maps::load_maps(&self.pool).await? {
            if let Some(fog) = fog {
                state.fog.insert(map.id, fog);
            }
            state.maps.insert(map.id, map);
        }
        for token in store::tokens::load_tokens(&self.pool).await? {
            state.tokens.insert(token.id, token);
        }
        for combat in store::combat::load_combats(&self.pool).await? {
            state.combats.insert(combat.id, combat);
        }
        for combatant in store::combat::load_combatants(&self.pool).await? {
            state.combatants.insert(combatant.id, combatant);
        }
        for character in store::characters::load_characters(&self.pool).await? {
            state.characters.insert(character.id, character);
        }
        for entry in store::journal::load_journal(&self.pool).await? {
            state.journal.insert(entry.id, entry);
        }
        for folder in store::journal::load_journal_folders(&self.pool).await? {
            state.journal_folders.insert(folder.id, folder);
        }
        for board in store::boards::load_boards(&self.pool).await? {
            state.boards.insert(board.id, board);
        }
        for node in store::boards::load_board_nodes(&self.pool).await? {
            state.board_nodes.insert(node.id, node);
        }
        for edge in store::boards::load_board_edges(&self.pool).await? {
            state.board_edges.insert(edge.id, edge);
        }
        for folder in store::library_folders::load_library_folders(&self.pool).await? {
            state.library_folders.insert(folder.id, folder);
        }
        for zone in store::maps::load_zones(&self.pool).await? {
            state.zones.insert(zone.id, zone);
        }
        for playlist in store::playlists::load_playlists(&self.pool).await? {
            state.playlists.insert(playlist.id, playlist);
        }
        for trigger in store::triggers::load_triggers(&self.pool).await? {
            state.triggers.insert(trigger.id, trigger);
        }
        for effect in store::effects::load_effects(&self.pool).await? {
            state.effects.insert(effect.id, effect);
        }
        for request in store::roll_requests::load_roll_requests(&self.pool).await? {
            state.roll_requests.insert(request.id, request);
        }
        state.plugin_runtime = store::runtime::load(&self.pool).await?;
        for plugin in store::plugins::load_plugins(&self.pool).await? {
            state.plugins.insert(plugin.id.clone(), plugin);
        }
        state.plugin_store = store::plugin_store::load(&self.pool).await?;
        state.presented_image = get_meta(&self.pool, "campaign.presented_image")
            .await?
            .map(|json| serde_json::from_str(&json))
            .transpose()?
            .flatten();
        state.system_plugin = get_meta(&self.pool, META_SYSTEM_PLUGIN)
            .await?
            .filter(|id| !id.is_empty());
        for asset in store::assets::load_assets(&self.pool).await? {
            state.assets.insert(asset.id, asset);
        }
        for user in store::users::load_users(&self.pool).await? {
            state.users.insert(user.id, user);
        }
        Ok((state, self.last_seq().await?))
    }
}
