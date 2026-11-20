//! Commands for the session task.

use std::path::PathBuf;

use dnd_game_core::Actor;
use dnd_protocol::{
    ChatMessageDto, ChatMessageId, EventBatch, IntentEnvelope, IntentOutcome, JournalEntryDto,
    JournalEntryId, RejectReason, Role, Seq, Snapshot, UserDto, UserId,
};
use tokio::sync::oneshot;

pub(super) enum Command {
    RollStatistics {
        role: Role,
        reply: oneshot::Sender<anyhow::Result<Vec<dnd_protocol::RollStatisticsDto>>>,
    },
    Submit {
        envelope: Box<IntentEnvelope>,
        actor: Actor,
        reply: oneshot::Sender<anyhow::Result<IntentOutcome>>,
    },
    Snapshot {
        role: Role,
        user: Option<UserId>,
        reply: oneshot::Sender<Snapshot>,
    },
    /// Events after `from`, filtered for one recipient (ADR-0053). `None` means the history is
    /// unavailable or the recipient's access changed: send a snapshot instead.
    Delta {
        from: Seq,
        role: Role,
        user: Option<UserId>,
        reply: oneshot::Sender<Option<EventBatch>>,
    },
    JournalEntry {
        id: JournalEntryId,
        role: Role,
        reply: oneshot::Sender<Option<JournalEntryDto>>,
    },
    ChatHistory {
        before: Option<ChatMessageId>,
        limit: usize,
        role: Role,
        reply: oneshot::Sender<anyhow::Result<Vec<ChatMessageDto>>>,
    },
    Join {
        user: UserDto,
        reply: oneshot::Sender<anyhow::Result<Result<(), RejectReason>>>,
    },
    AssetVisible {
        sha256: String,
        role: Role,
        reply: oneshot::Sender<bool>,
    },
    PluginVisible {
        sha256: String,
        reply: oneshot::Sender<bool>,
    },
    Export {
        out: PathBuf,
        reply: oneshot::Sender<anyhow::Result<()>>,
    },
    Stop {
        reason: &'static str,
        reply: oneshot::Sender<()>,
    },
}
