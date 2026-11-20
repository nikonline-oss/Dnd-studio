//! Handle for the session task.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use dnd_game_core::Actor;
use dnd_protocol::{
    ChatMessageDto, ChatMessageId, EventBatch, IntentEnvelope, IntentOutcome, JournalEntryDto,
    JournalEntryId, RejectReason, Role, Seq, Snapshot, UserDto, UserId,
};
use tokio::sync::{broadcast, oneshot};

use crate::now_ms;

use super::commands::Command;
use super::{Broadcast, ConnectionGuard, SERVER_RESTART, SessionGone, SessionHandle};

impl SessionHandle {
    async fn ask<T>(
        &self,
        command: impl FnOnce(oneshot::Sender<T>) -> Command,
    ) -> Result<T, SessionGone> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(command(reply))
            .await
            .map_err(|_| SessionGone)?;
        rx.await.map_err(|_| SessionGone)
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Arc<Broadcast>> {
        self.events.subscribe()
    }

    /// Resolves once the session has ended, with the reason for its connections.
    pub async fn ended(&self) -> &'static str {
        let mut closed = self.closed.clone();
        let _ = closed.wait_for(Option::is_some).await;
        self.end_reason()
    }

    /// Why the session ended (a task that vanished without saying is treated as a restart).
    #[must_use]
    pub fn end_reason(&self) -> &'static str {
        self.closed.borrow().unwrap_or(SERVER_RESTART)
    }

    pub async fn submit(
        &self,
        envelope: IntentEnvelope,
        actor: Actor,
    ) -> Result<anyhow::Result<IntentOutcome>, SessionGone> {
        self.ask(|reply| Command::Submit {
            envelope: Box::new(envelope),
            actor,
            reply,
        })
        .await
    }

    /// What `role` sees now.
    pub async fn snapshot(&self, role: Role) -> Result<Snapshot, SessionGone> {
        self.ask(|reply| Command::Snapshot {
            role,
            user: None,
            reply,
        })
        .await
    }

    pub async fn snapshot_for_user(
        &self,
        role: Role,
        user: UserId,
    ) -> Result<Snapshot, SessionGone> {
        self.ask(|reply| Command::Snapshot {
            role,
            user: Some(user),
            reply,
        })
        .await
    }

    /// What the recipient missed since `from`, or `None` when a snapshot is required (ADR-0053).
    pub async fn delta(
        &self,
        from: Seq,
        role: Role,
        user: Option<UserId>,
    ) -> Result<Option<EventBatch>, SessionGone> {
        self.ask(|reply| Command::Delta {
            from,
            role,
            user,
            reply,
        })
        .await
    }

    /// The entry's text if `role` may read it.
    pub async fn journal_entry(
        &self,
        id: JournalEntryId,
        role: Role,
    ) -> Result<Option<JournalEntryDto>, SessionGone> {
        self.ask(|reply| Command::JournalEntry { id, role, reply })
            .await
    }

    pub async fn roll_statistics(
        &self,
        role: Role,
    ) -> Result<anyhow::Result<Vec<dnd_protocol::RollStatisticsDto>>, SessionGone> {
        self.ask(|reply| Command::RollStatistics { role, reply })
            .await
    }

    pub async fn chat_history(
        &self,
        before: Option<ChatMessageId>,
        limit: usize,
        role: Role,
    ) -> Result<anyhow::Result<Vec<ChatMessageDto>>, SessionGone> {
        self.ask(|reply| Command::ChatHistory {
            before,
            limit,
            role,
            reply,
        })
        .await
    }

    /// Makes `user` a user of the campaign (no event when nothing changes).
    pub async fn join(
        &self,
        user: UserDto,
    ) -> Result<anyhow::Result<Result<(), RejectReason>>, SessionGone> {
        self.ask(|reply| Command::Join { user, reply }).await
    }

    /// Whether `role` may download the served file with this hash.
    pub async fn asset_visible(&self, sha256: String, role: Role) -> Result<bool, SessionGone> {
        self.ask(|reply| Command::AssetVisible {
            sha256,
            role,
            reply,
        })
        .await
    }

    pub async fn plugin_visible(&self, sha256: String) -> Result<bool, SessionGone> {
        self.ask(|reply| Command::PluginVisible { sha256, reply })
            .await
    }

    /// Writes the campaign archive (database + served assets) to `out`.
    pub async fn export(&self, out: PathBuf) -> Result<anyhow::Result<()>, SessionGone> {
        self.ask(|reply| Command::Export { out, reply }).await
    }

    /// Closes the campaign file; connections close with `reason`.
    pub async fn stop(&self, reason: &'static str) {
        self.ask(|reply| Command::Stop { reason, reply }).await.ok();
    }

    /// Counts a WS connection for as long as the guard lives.
    pub fn connected(&self) -> ConnectionGuard {
        self.connections.fetch_add(1, Ordering::SeqCst);
        self.touch();
        ConnectionGuard {
            connections: self.connections.clone(),
            last_activity: self.last_activity.clone(),
        }
    }

    #[must_use]
    pub fn connection_count(&self) -> usize {
        self.connections.load(Ordering::SeqCst)
    }

    #[must_use]
    pub fn last_activity(&self) -> i64 {
        self.last_activity.load(Ordering::SeqCst)
    }

    pub fn touch(&self) {
        self.last_activity.fetch_max(now_ms(), Ordering::SeqCst);
    }
}

impl Drop for ConnectionGuard {
    fn drop(&mut self) {
        self.connections.fetch_sub(1, Ordering::SeqCst);
        self.last_activity.fetch_max(now_ms(), Ordering::SeqCst);
    }
}
