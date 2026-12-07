//! The authoritative intent pipeline over a campaign file, shared by local play (desktop) and the
//! session server (ADR-0001, ADR-0022).
//!
//! Persistence is write-through (ADR-0014): every accepted batch is committed before the in-memory
//! state changes and before anyone is told about it. Time comes in as `now_ms` (ADR-0008).
//!
//! Module map (EV1.3c, ADR-0077): this facade keeps the engine type, lifecycle and read access;
//! `submit` owns the intent pipeline, `history` the undo/rebuild path, `commit` the single ordinary
//! commit, `pending` the offline projection, `checkpoints` the checkpoint policy and `view` the
//! snapshot/chat/journal reads.

use std::collections::VecDeque;

use dnd_game_core::{GameRng, GameState, IntentWindow, JournalChain, RecentIntents};
use dnd_protocol::{CHAT_SNAPSHOT_LEN, ChatMessageDto, IntentOutcome, Seq};

use crate::campaign::CampaignDb;
use crate::error::DbError;

mod checkpoints;
mod commit;
mod history;
mod pending;
mod submit;
mod view;

pub use checkpoints::CheckpointPolicy;

/// Errors of [`CampaignEngine`]. Rejections by the rules are outcomes, not errors.
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error(transparent)]
    Db(#[from] DbError),
    /// The event counter reached the largest integer JavaScript represents exactly.
    #[error("event sequence reached 2^53-1")]
    SeqExhausted,
}

/// An open campaign file and its authoritative state.
pub struct CampaignEngine {
    db: CampaignDb,
    state: GameState,
    next_seq: Seq,
    /// Working randomness (ADR-0050): the OS CSPRNG in play, a seeded generator in tests.
    rng: Box<dyn GameRng + Send + Sync>,
    /// Outcomes of recent intents by `intent_id` (ADR-0015).
    recent: RecentIntents<IntentOutcome>,
    /// The last `CHAT_SNAPSHOT_LEN` chat messages for snapshots (older ones are paged from the DB).
    chat: VecDeque<ChatMessageDto>,
    /// Rolling chain over the stored journal, kept in step with every committed batch.
    chain: JournalChain,
    /// When to write a journal checkpoint.
    checkpoints: CheckpointPolicy,
    /// Safe Mode drops rules in memory only; a checkpoint taken now would freeze that.
    safe_mode: bool,
}

impl std::fmt::Debug for CampaignEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CampaignEngine")
            .field("next_seq", &self.next_seq)
            .field("chat", &self.chat.len())
            .finish_non_exhaustive()
    }
}

impl CampaignEngine {
    /// Loads the state, the idempotency window and the recent chat from `db`. On failure the
    /// database is closed before returning, so the file is released at once (Windows keeps it
    /// locked otherwise).
    pub async fn load(
        db: CampaignDb,
        window: IntentWindow,
        rng: Box<dyn GameRng + Send + Sync>,
        now_ms: i64,
    ) -> Result<Self, DbError> {
        match Self::read(&db, window, now_ms).await {
            Ok((state, last_seq, recent, chat)) => {
                let chain = db.journal_chain().await?;
                Ok(Self {
                    db,
                    state,
                    next_seq: last_seq.next(),
                    rng,
                    recent,
                    chat: chat.into(),
                    chain,
                    checkpoints: CheckpointPolicy::disabled(),
                    safe_mode: false,
                })
            }
            Err(e) => {
                db.close().await.ok();
                Err(e)
            }
        }
    }

    async fn read(
        db: &CampaignDb,
        window: IntentWindow,
        now_ms: i64,
    ) -> Result<
        (
            GameState,
            Seq,
            RecentIntents<IntentOutcome>,
            Vec<ChatMessageDto>,
        ),
        DbError,
    > {
        let (state, last_seq) = db.load_state().await?;
        // Accepted intents survive restarts through `event_log`; rejections are remembered per run.
        let mut recent = RecentIntents::new(window);
        for r in db
            .recent_intents(window.max_count, window.since_ms(now_ms))
            .await?
        {
            recent.insert(
                r.intent_id,
                r.intent_hash,
                IntentOutcome::Accepted { seq: r.last_seq },
                r.at_ms,
            );
        }
        recent.prune(now_ms);
        let chat = db.chat_history(None, CHAT_SNAPSHOT_LEN).await?;
        Ok((state, last_seq, recent, chat))
    }

    /// Opens the campaign without its rules (ADR-0057): plugins, triggers and the saved rules
    /// process are dropped *in memory only*. The file is untouched, so a normal reopen restores
    /// them; edits made in this mode are ordinary events and stay.
    ///
    /// Intended for recovery: a broken plugin cannot be uninstalled or a sheet fixed if opening
    /// the campaign executes the same rules again.
    pub fn enter_safe_mode(&mut self) {
        self.safe_mode = true;
        self.state.plugins.clear();
        self.state.system_plugin = None;
        self.state.triggers.clear();
        self.state.plugin_runtime = Default::default();
    }

    #[must_use]
    pub fn state(&self) -> &GameState {
        &self.state
    }

    #[must_use]
    pub fn db(&self) -> &CampaignDb {
        &self.db
    }

    /// Sequence number of the last committed event (0 = none yet).
    #[must_use]
    pub fn last_seq(&self) -> Seq {
        Seq(self.next_seq.0 - 1)
    }

    /// Moves the WAL into the main file (periodic housekeeping, not needed for durability).
    pub async fn checkpoint(&self) -> Result<(), DbError> {
        self.db.checkpoint().await
    }

    /// Checkpoints and closes the database.
    pub async fn close(self) -> Result<(), DbError> {
        self.db.close().await
    }
}
