//! Queries for the session task.

use dnd_game_core::{PlayersSee, sees_everything, snapshot_for};
use dnd_protocol::{
    AssetUsage, ChatMessageDto, ChatMessageId, JournalEntryDto, JournalEntryId, JournalVisibility,
    Role, Snapshot, UserId,
};

use super::runtime::SessionTask;

impl SessionTask {
    pub(super) fn snapshot(&self, role: Role, user: Option<UserId>) -> Snapshot {
        let engine = &self.engine;
        if let Some(user) = user {
            dnd_game_core::snapshot_for_user(
                role,
                user,
                engine.state(),
                engine.last_seq(),
                engine.recent_chat(),
            )
        } else {
            snapshot_for(
                role,
                engine.state(),
                engine.last_seq(),
                engine.recent_chat(),
            )
        }
    }

    pub(super) fn journal_entry(&self, id: JournalEntryId, role: Role) -> Option<JournalEntryDto> {
        self.engine
            .journal_entry(&id)
            .filter(|entry| sees_everything(role) || entry.visibility == JournalVisibility::Players)
    }

    pub(super) async fn roll_statistics(
        &self,
        role: Role,
    ) -> anyhow::Result<Vec<dnd_protocol::RollStatisticsDto>> {
        self.engine
            .db()
            .roll_statistics(role)
            .await
            .map_err(Into::into)
    }

    pub(super) async fn chat_history(
        &self,
        before: Option<ChatMessageId>,
        limit: usize,
        role: Role,
    ) -> anyhow::Result<Vec<ChatMessageDto>> {
        self.engine
            .db()
            .chat_history_for(before, limit, role)
            .await
            .map_err(Into::into)
    }

    pub(super) fn asset_visible(&self, sha256: String, role: Role) -> bool {
        let engine = &self.engine;
        let state = engine.state();
        let ids = if sees_everything(role) {
            None
        } else {
            Some(PlayersSee::of(state).assets)
        };
        // A sound's hash is the right to fetch it: players learn it only from a
        // `SoundPlayed` event (ADR-0026).
        let sound = state
            .assets
            .values()
            .any(|a| a.usage == AssetUsage::Audio && a.sha256 == sha256)
            || state
                .playlists
                .values()
                .any(|p| p.tracks.iter().any(|t| t.sha256 == sha256));
        sound
            || state
                .assets
                .values()
                .filter(|a| ids.as_ref().is_none_or(|ids| ids.contains(&a.id)))
                .any(|a| {
                    a.thumbnail_sha256 == sha256
                        || a.display_sha256.as_deref() == Some(sha256.as_str())
                        || a.tiles.iter().any(|t| t.sha256 == sha256)
                })
    }

    pub(super) fn plugin_visible(&self, sha256: String) -> bool {
        self.engine
            .state()
            .plugins
            .values()
            .any(|plugin| plugin.archive_sha256 == sha256)
    }
}
