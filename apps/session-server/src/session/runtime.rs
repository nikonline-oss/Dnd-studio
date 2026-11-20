//! Runtime for the session task.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicI64;
use std::time::Duration;

use dnd_db::CampaignEngine;
use tokio::sync::{broadcast, mpsc};

use crate::now_ms;

use super::commands::Command;
use super::replay::{Checkpoint, delta};
use super::{Broadcast, DEADLINE_POLL, SERVER_RESTART};

/// State owned by one running session task, shared by its purpose-specific operations.
pub(super) struct SessionTask {
    pub(super) engine: CampaignEngine,
    pub(super) checkpoint: Checkpoint,
    pub(super) events: broadcast::Sender<Arc<Broadcast>>,
    pub(super) last_activity: Arc<AtomicI64>,
    pub(super) assets: PathBuf,
}

pub(super) async fn run(
    engine: CampaignEngine,
    rx: mpsc::Receiver<Command>,
    events: broadcast::Sender<Arc<Broadcast>>,
    last_activity: Arc<AtomicI64>,
    assets: PathBuf,
) -> &'static str {
    // Clone once at task startup; replay refreshes only when its original window expires.
    let checkpoint = Some((engine.last_seq(), engine.state().clone()));
    SessionTask {
        engine,
        checkpoint,
        events,
        last_activity,
        assets,
    }
    .run(rx)
    .await
}

impl SessionTask {
    async fn run(mut self, mut rx: mpsc::Receiver<Command>) -> &'static str {
        loop {
            let wait = match self.engine.next_deadline() {
                Some(deadline) => {
                    let remaining = deadline.saturating_sub(now_ms()).max(0);
                    Duration::from_millis(u64::try_from(remaining).unwrap_or(u64::MAX))
                        .min(DEADLINE_POLL)
                }
                None => DEADLINE_POLL,
            };
            let sleep = tokio::time::sleep(wait);
            tokio::pin!(sleep);
            let command = tokio::select! {
                command = rx.recv() => command,
                () = &mut sleep => {
                    super::expiry::expire_and_broadcast(&mut self.engine, &self.events, &mut self.checkpoint).await;
                    continue;
                }
            };
            let Some(command) = command else { break };
            match command {
                Command::Submit {
                    envelope,
                    actor,
                    reply,
                } => {
                    let _ = reply.send(self.submit(&envelope, actor).await);
                }
                Command::Snapshot { role, user, reply } => {
                    let _ = reply.send(self.snapshot(role, user));
                }
                Command::Delta {
                    from,
                    role,
                    user,
                    reply,
                } => {
                    let _ = reply.send(
                        delta(&self.engine, self.checkpoint.as_ref(), from, role, user).await,
                    );
                }
                Command::JournalEntry { id, role, reply } => {
                    let _ = reply.send(self.journal_entry(id, role));
                }
                Command::RollStatistics { role, reply } => {
                    let _ = reply.send(self.roll_statistics(role).await);
                }
                Command::ChatHistory {
                    before,
                    limit,
                    role,
                    reply,
                } => {
                    let _ = reply.send(self.chat_history(before, limit, role).await);
                }
                Command::Join { user, reply } => {
                    let _ = reply.send(self.join(user).await);
                }
                Command::AssetVisible {
                    sha256,
                    role,
                    reply,
                } => {
                    let _ = reply.send(self.asset_visible(sha256, role));
                }
                Command::Export { out, reply } => {
                    let _ =
                        reply.send(super::archive::export(&self.engine, &self.assets, &out).await);
                }
                Command::PluginVisible { sha256, reply } => {
                    let _ = reply.send(self.plugin_visible(sha256));
                }
                Command::Stop { reason, reply } => {
                    if let Err(e) = self.engine.close().await {
                        tracing::error!(error = %e, "closing a session failed");
                    }
                    let _ = reply.send(());
                    return reason;
                }
            }
        }
        self.engine.close().await.ok();
        SERVER_RESTART
    }
}
