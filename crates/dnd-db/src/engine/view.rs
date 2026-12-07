//! Read-only snapshot, chat and journal views over the in-memory state (EV1.3c).

use dnd_protocol::{
    CHAT_SNAPSHOT_LEN, ChatMessageDto, ChatMessageId, JournalEntryDto, JournalEntryId, Snapshot,
};

use crate::error::DbError;

use super::CampaignEngine;

impl CampaignEngine {
    /// The full (unfiltered) state with the recent chat.
    #[must_use]
    pub fn snapshot(&self) -> Snapshot {
        let mut snapshot = self.state.to_snapshot(self.last_seq());
        snapshot.chat = self.chat.iter().cloned().collect();
        snapshot
    }

    /// The recent chat, oldest first (what snapshots carry).
    pub fn recent_chat(&self) -> impl Iterator<Item = &ChatMessageDto> {
        self.chat.iter()
    }

    /// Older chat messages, oldest first, before message `before` (or the newest).
    pub async fn chat_history(
        &self,
        before: Option<ChatMessageId>,
        limit: usize,
    ) -> Result<Vec<ChatMessageDto>, DbError> {
        self.db
            .chat_history(before, limit.min(CHAT_SNAPSHOT_LEN))
            .await
    }

    /// Full text of a journal entry (snapshots carry only the index).
    #[must_use]
    pub fn journal_entry(&self, id: &JournalEntryId) -> Option<JournalEntryDto> {
        self.state.journal.get(id).cloned()
    }
}
