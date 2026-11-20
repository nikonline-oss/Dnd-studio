//! History for remote play.

use dnd_protocol::{ChatMessageDto, JournalEntryDto, JournalEntryId};

use crate::error::IpcError;

use super::RemoteSession;

impl RemoteSession {
    pub async fn journal_entry(&self, id: JournalEntryId) -> Result<JournalEntryDto, IpcError> {
        self.connection
            .journal_entry(id)
            .await?
            .ok_or_else(|| IpcError::user("not_found", "journal entry not found"))
    }

    pub async fn roll_statistics(&self) -> Result<Vec<dnd_protocol::RollStatisticsDto>, IpcError> {
        Ok(self
            .http
            .roll_statistics(self.entry.session_id, &self.token)
            .await?)
    }

    pub async fn chat_history(
        &self,
        before: Option<dnd_protocol::ChatMessageId>,
        limit: u32,
    ) -> Result<Vec<ChatMessageDto>, IpcError> {
        Ok(self
            .http
            .chat_history(self.entry.session_id, &self.token, before, limit)
            .await?)
    }
}
