//! The authoritative intent pipeline over a campaign file, shared by local play (desktop) and the
//! session server (ADR-0001, ADR-0022).
//!
//! Persistence is write-through (ADR-0014): every accepted batch is committed before the in-memory
//! state changes and before anyone is told about it. Time comes in as `now_ms` (ADR-0008).

use std::collections::VecDeque;

use dnd_game_core::void_policy::{SceneBoundary, VoidDecision, VoidRequest, evaluate};
use dnd_game_core::{
    Actor, ExecutionTrace, GameRng, GameState, IntentWindow, JournalChain, Recall, RecentIntents,
    StateCheckpoint, apply_traced, evolve_all,
};
use dnd_protocol::{
    CHAT_SNAPSHOT_LEN, ChatMessageDto, ChatMessageId, Event, EventBatch, Intent, IntentEnvelope,
    IntentOutcome, JournalEntryDto, JournalEntryId, PayloadHash, RejectReason, Seq, Snapshot,
    UserId,
};

use crate::campaign::{BatchRecord, CampaignDb};
use crate::error::DbError;

/// Errors of [`CampaignEngine`]. Rejections by the rules are outcomes, not errors.
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error(transparent)]
    Db(#[from] DbError),
    /// The event counter reached the largest integer JavaScript represents exactly.
    #[error("event sequence reached 2^53-1")]
    SeqExhausted,
}

/// When the engine writes a journal checkpoint after a committed batch (ADR-0071).
///
/// Off by default in the library: a checkpoint is a recovery base, and a test or a tool should not
/// pay for one unless it asked. The desktop local server and the session server switch it on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CheckpointPolicy {
    /// Write a checkpoint when the last committed sequence is a positive multiple of this.
    pub cadence: Option<u64>,
    /// How many checkpoints to keep.
    pub retention: usize,
}

impl CheckpointPolicy {
    /// No checkpoints.
    #[must_use]
    pub const fn disabled() -> Self {
        Self {
            cadence: None,
            retention: crate::campaign::checkpoints::DEFAULT_CHECKPOINT_RETENTION,
        }
    }

    /// A checkpoint every `events` committed events, keeping `retention` of them.
    #[must_use]
    pub const fn every(events: u64, retention: usize) -> Self {
        Self {
            cadence: Some(events),
            retention,
        }
    }

    /// Whether `last_seq` is a checkpoint point.
    #[must_use]
    fn due(self, last_seq: Seq) -> bool {
        match self.cadence {
            Some(cadence) if cadence > 0 => {
                let cadence = i64::try_from(cadence).unwrap_or(i64::MAX);
                last_seq.0 > 0 && last_seq.0 % cadence == 0
            }
            _ => false,
        }
    }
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

    /// Enables journal checkpoints for this engine.
    #[must_use]
    pub fn with_checkpoint_policy(mut self, policy: CheckpointPolicy) -> Self {
        self.checkpoints = policy;
        self
    }

    /// Current journal chain head; a checkpoint records it as `prefix_hash`.
    #[must_use]
    pub fn journal_head(&self) -> dnd_game_core::StateHash {
        self.chain.head()
    }

    /// The newest verified checkpoint, or `None` when the campaign predates checkpoints.
    ///
    /// A stored checkpoint that fails its own hash is reported as an error from `latest_..`; this
    /// helper only checks it against the journal head and returns `None` when it does not belong.
    pub async fn verified_checkpoint(&self) -> Result<Option<StateCheckpoint>, DbError> {
        let Some(checkpoint) = self.db.latest_state_checkpoint().await? else {
            return Ok(None);
        };
        if checkpoint.journal_seq > self.last_seq() {
            tracing::warn!(
                code = "future_seq",
                seq = checkpoint.journal_seq.0,
                last = self.last_seq().0,
                "checkpoint is ahead of the journal; ignoring it"
            );
            return Ok(None);
        }
        // The checkpoint describes the journal at its own sequence, not today's head.
        let chain = match self.db.journal_chain_at(checkpoint.journal_seq).await {
            Ok(chain) => chain,
            Err(error) => {
                tracing::warn!(error = %error, "checkpoint rejected: journal unreadable");
                return Ok(None);
            }
        };
        if let Err(code) = crate::campaign::checkpoints::verify_checkpoint(&checkpoint, &chain) {
            tracing::warn!(code = %code, seq = checkpoint.journal_seq.0, "checkpoint rejected");
            return Ok(None);
        }
        Ok(Some(checkpoint))
    }

    /// The undo path: authorise against the journal, write the audit event, rebuild (ADR-0073).
    #[allow(clippy::too_many_arguments)]
    async fn submit_void(
        &mut self,
        envelope: &IntentEnvelope,
        actor: &Actor,
        now_ms: i64,
        target: Seq,
        last: Seq,
        reason: &str,
        retroactive: bool,
        hash: PayloadHash,
        precondition: Result<(), RejectReason>,
    ) -> Result<(IntentOutcome, Option<EventBatch>), EngineError> {
        let refuse = |code: &str| IntentOutcome::Rejected {
            reason: RejectReason::VoidRefused {
                reason: code.to_owned(),
            },
        };
        if let Err(reason) = precondition {
            return Ok((IntentOutcome::Rejected { reason }, None));
        }
        // Shape: a descending or out-of-range batch is malformed, not merely refused.
        if target.0 <= 0 || target > last {
            return Ok((
                IntentOutcome::Rejected {
                    reason: RejectReason::Invalid {
                        field: "target_seq".to_owned(),
                    },
                },
                None,
            ));
        }
        if reason.trim().is_empty() || reason.chars().count() > 512 {
            return Ok((
                IntentOutcome::Rejected {
                    reason: RejectReason::Invalid {
                        field: "reason".to_owned(),
                    },
                },
                None,
            ));
        }
        // Role first, so a player cannot learn from a refusal whether a target exists.
        if !actor.role.is_game_master() {
            return Ok((refuse("forbidden_role"), None));
        }
        if !self.db.batch_exists(target, last).await? {
            return Ok((refuse("unknown_target"), None));
        }
        let voided = self.db.voided_sequences().await?;
        let already: Vec<Seq> = (target.0..=last.0).map(Seq).collect();
        if already.iter().all(|seq| voided.contains(seq)) {
            // A repeated undo is not an error: the caller gets the original outcome and nothing
            // new is applied, which is also what makes a retry after reconnect safe.
            let batch = EventBatch {
                seq: self.next_seq,
                caused_by: Some(envelope.intent_id),
                events: Vec::new(),
            };
            self.db
                .project(&[BatchRecord {
                    batch: batch.clone(),
                    intent_hash: Some(hash),
                    actor: Some(actor.user_id),
                    at_ms: now_ms,
                }])
                .await?;
            let outcome = IntentOutcome::Accepted {
                seq: batch.last_seq(),
            };
            self.recent
                .insert(envelope.intent_id, Some(hash), outcome.clone(), now_ms);
            return Ok((outcome, None));
        }
        if already.iter().any(|seq| voided.contains(seq)) {
            return Ok((refuse("partially_voided"), None));
        }
        // A boundary is never undoable, and this covers every boundary in the range, not only the
        // last one the policy knows about.
        if self.db.range_contains_scene_end(target, last).await? {
            return Ok((refuse("boundary_itself"), None));
        }
        let boundary = match self.db.last_scene_end().await? {
            Some(seq) => SceneBoundary::at(seq),
            None => SceneBoundary::none(),
        };
        let decision = evaluate(
            VoidRequest {
                role: actor.role,
                target,
                retroactive,
                has_dependents: self.db.has_surviving_dependents(last).await?,
                target_exists: true,
            },
            boundary,
        );
        if let VoidDecision::Refused(refusal) = decision {
            return Ok((refuse(refusal.code()), None));
        }

        let batch = EventBatch {
            seq: self.next_seq,
            caused_by: Some(envelope.intent_id),
            events: vec![Event::EventVoided {
                target_seq: target,
                last_seq: last,
                reason: reason.to_owned(),
                retroactive,
                by: actor.user_id,
            }],
        };
        // Deliberately not `commit`: a checkpoint taken here would capture the state the undo is
        // about to remove. The journal is written, then every base over the undone facts is
        // pruned and the projection is rebuilt from what survives.
        self.db
            .project(&[BatchRecord {
                batch: batch.clone(),
                intent_hash: Some(hash),
                actor: Some(actor.user_id),
                at_ms: now_ms,
            }])
            .await?;
        for event in &batch.events {
            if let Ok(bytes) = serde_json::to_string(event) {
                self.chain.extend(bytes.as_bytes());
            }
        }
        self.next_seq = batch.last_seq().next();

        self.db.prune_checkpoints_from(target).await?;
        let voided = self.db.voided_sequences().await?;
        self.rebuild_projection(&voided).await?;

        let outcome = IntentOutcome::Accepted {
            seq: batch.last_seq(),
        };
        self.recent
            .insert(envelope.intent_id, Some(hash), outcome.clone(), now_ms);
        Ok((outcome, Some(batch)))
    }

    /// Rebuilds the event-derived tables from the journal and reloads the in-memory state.
    ///
    /// `voided` names sequences whose facts must not be projected (an empty set reproduces the
    /// incremental projection). The journal, receipts and checkpoints are not touched, so the
    /// sequence counter and the idempotency window stay valid; only the derived tables and the
    /// state that mirrors them are recomputed. EV-2.4b calls this after committing a void.
    pub async fn rebuild_projection(
        &mut self,
        voided: &std::collections::BTreeSet<Seq>,
    ) -> Result<crate::campaign::rebuild::RebuildReport, EngineError> {
        let report = self.db.rebuild_projection(voided).await?;
        self.reload_state_from_db().await?;
        Ok(report)
    }

    /// Reloads the in-memory state and chat from the database, keeping the sequence counter.
    ///
    /// Used after a rebuild, when the tables changed underneath the engine. Rules are reloaded as
    /// stored: a Safe Mode engine keeps its reduced rules only until it is reopened.
    pub async fn reload_state_from_db(&mut self) -> Result<(), EngineError> {
        let (state, _last) = self.db.load_state().await?;
        self.state = state;
        self.chat = self.db.chat_history(None, CHAT_SNAPSHOT_LEN).await?.into();
        Ok(())
    }

    /// Sequence number of the last committed event (0 = none yet).
    #[must_use]
    pub fn last_seq(&self) -> Seq {
        Seq(self.next_seq.0 - 1)
    }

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

    /// Runs the intent pipeline for `actor`: `apply` → commit the batch (`event_log` + projection,
    /// one transaction) → `evolve`. Memory changes only after the commit, so a storage failure
    /// leaves memory, disk and the sequence counter untouched; the caller then broadcasts the batch.
    ///
    /// Idempotent by `intent_id` (ADR-0015): a repeat returns the original outcome and no batch;
    /// the same id with a different payload is rejected with `IntentIdReused`.
    pub async fn submit(
        &mut self,
        envelope: &IntentEnvelope,
        actor: &Actor,
        now_ms: i64,
    ) -> Result<(IntentOutcome, Option<EventBatch>), EngineError> {
        self.submit_recording(envelope, actor, now_ms, false, Ok(()))
            .await
    }

    /// Adapter checks (e.g. an uploaded package) can reject a new intent, never bypass core rules.
    /// Cached/durable receipts take precedence so external changes cannot alter a retry's result.
    pub async fn submit_with_precondition(
        &mut self,
        envelope: &IntentEnvelope,
        actor: &Actor,
        now_ms: i64,
        precondition: Result<(), RejectReason>,
    ) -> Result<(IntentOutcome, Option<EventBatch>), EngineError> {
        self.submit_recording(envelope, actor, now_ms, false, precondition)
            .await
    }

    /// Same pipeline with the replay operation committed in the event transaction.
    pub async fn submit_offline(
        &mut self,
        envelope: &IntentEnvelope,
        actor: &Actor,
        now_ms: i64,
    ) -> Result<(IntentOutcome, Option<EventBatch>), EngineError> {
        self.submit_recording(envelope, actor, now_ms, true, Ok(()))
            .await
    }

    /// Look up an original outcome before adapter I/O, preserving the payload-hash check.
    pub async fn recall_intent(
        &mut self,
        envelope: &IntentEnvelope,
        now_ms: i64,
    ) -> Result<Option<IntentOutcome>, EngineError> {
        let hash = envelope.payload_hash();
        match self.recent.recall(&envelope.intent_id, &hash, now_ms) {
            Recall::New => {}
            Recall::Repeat(outcome) => {
                tracing::debug!(intent_id = %envelope.intent_id, "duplicate intent");
                return Ok(Some(outcome.clone()));
            }
            Recall::Reused => {
                tracing::warn!(intent_id = %envelope.intent_id, "intent_id reused with other data");
                let reason = RejectReason::IntentIdReused;
                return Ok(Some(IntentOutcome::Rejected { reason }));
            }
        }
        if let Some(receipt) = self.db.accepted_intent(envelope.intent_id).await? {
            let accepted = IntentOutcome::Accepted {
                seq: receipt.last_seq,
            };
            self.recent.insert(
                envelope.intent_id,
                receipt.intent_hash,
                accepted.clone(),
                now_ms,
            );
            if receipt.intent_hash.is_some_and(|stored| stored != hash) {
                return Ok(Some(IntentOutcome::Rejected {
                    reason: RejectReason::IntentIdReused,
                }));
            }
            return Ok(Some(accepted));
        }
        Ok(None)
    }

    async fn submit_recording(
        &mut self,
        envelope: &IntentEnvelope,
        actor: &Actor,
        now_ms: i64,
        offline: bool,
        precondition: Result<(), RejectReason>,
    ) -> Result<(IntentOutcome, Option<EventBatch>), EngineError> {
        let hash = envelope.payload_hash();
        if let Some(outcome) = self.recall_intent(envelope, now_ms).await? {
            return Ok((outcome, None));
        }
        // Undo is decided against the journal, which `apply` cannot see, so it takes its own path
        // (ADR-0073). It is not routed through `decide`, where it would fail closed.
        if let Intent::VoidBatch {
            target_seq,
            last_seq,
            reason,
            retroactive,
        } = &envelope.intent
        {
            return self
                .submit_void(
                    envelope,
                    actor,
                    now_ms,
                    *target_seq,
                    *last_seq,
                    reason,
                    *retroactive,
                    hash,
                    precondition,
                )
                .await;
        }
        // The core has no clock: the server stamps the arrival time, and the core reads
        // `ts_ms` only from there (deadlines of real-time token effects, ADR-0024).
        let stamped = IntentEnvelope {
            ts_ms: now_ms,
            ..envelope.clone()
        };
        let (events, trace) = match precondition
            .and_then(|()| apply_traced(&self.state, &stamped, actor, &mut *self.rng))
        {
            Ok(result) => result,
            Err(reason) => {
                tracing::debug!(
                    intent = envelope.intent.kind(),
                    code = reason.code(),
                    "intent rejected"
                );
                let outcome = IntentOutcome::Rejected { reason };
                self.recent
                    .insert(envelope.intent_id, Some(hash), outcome.clone(), now_ms);
                return Ok((outcome, None));
            }
        };
        log_trace(envelope.intent.kind(), &trace);
        let batch = EventBatch {
            seq: self.next_seq,
            caused_by: Some(envelope.intent_id),
            events,
        };
        self.commit(
            batch.clone(),
            Some(hash),
            Some(actor.user_id),
            now_ms,
            offline.then_some(envelope),
            None,
        )
        .await?;
        let outcome = IntentOutcome::Accepted {
            seq: batch.last_seq(),
        };
        self.recent
            .insert(envelope.intent_id, Some(hash), outcome.clone(), now_ms);
        Ok((outcome, Some(batch)))
    }

    /// Rebuild the provisional local view without changing the envelopes sent to the server.
    pub async fn materialize_pending(
        &mut self,
        actor: &Actor,
        now_ms: i64,
    ) -> Result<(), EngineError> {
        for operation in self.db.pending_ops().await? {
            if operation.projected {
                continue;
            }
            let original = operation.envelope;
            if let Some(receipt) = self.db.accepted_intent(original.intent_id).await? {
                if receipt
                    .intent_hash
                    .is_none_or(|hash| hash == original.payload_hash())
                {
                    self.db.mark_pending_projected(operation.id).await?;
                }
                continue;
            }
            let mut preview = original.clone();
            preview.ts_ms = now_ms;
            if preview.intent.version_policy() == dnd_protocol::VersionPolicy::Checked {
                let Ok(version) = dnd_game_core::current_version(&self.state, &preview.intent)
                else {
                    continue;
                };
                preview.expected_version = Some(version);
            }
            let events = match apply_traced(&self.state, &preview, actor, &mut *self.rng) {
                Ok((events, trace)) => {
                    log_trace(preview.intent.kind(), &trace);
                    events
                }
                Err(reason) => {
                    tracing::warn!(
                        intent = preview.intent.kind(),
                        code = reason.code(),
                        "offline edit cannot be projected onto the current base"
                    );
                    continue;
                }
            };
            let batch = EventBatch {
                seq: self.next_seq,
                caused_by: Some(original.intent_id),
                events,
            };
            self.commit(
                batch,
                Some(original.payload_hash()),
                Some(actor.user_id),
                now_ms,
                None,
                Some(operation.id),
            )
            .await?;
        }
        Ok(())
    }

    /// Removes real-time effects whose deadline has passed (ADR-0056): the internal command of the
    /// shared pipeline that adapters schedule. Writes before returning the batch, so the change is
    /// durable before anyone is told; `None` means nothing was due.
    ///
    /// Safe to call repeatedly and concurrently with user intents: an effect that is already gone
    /// produces no event, and a command that runs first simply leaves this call nothing to do.
    pub async fn expire_due(&mut self, now_ms: i64) -> Result<Option<EventBatch>, EngineError> {
        let events = dnd_game_core::expire_due_effects(self.state(), now_ms);
        if events.is_empty() {
            return Ok(None);
        }
        self.commit_events(events, None, now_ms).await.map(Some)
    }

    /// The next instant a real-time effect must be removed (ADR-0056).
    #[must_use]
    pub fn next_deadline(&self) -> Option<i64> {
        dnd_game_core::next_real_deadline(self.state())
    }

    /// Commits events that no intent caused (the server's own, e.g. a participant joining) the
    /// same write-through way. Returns the batch to broadcast.
    pub async fn commit_events(
        &mut self,
        events: Vec<Event>,
        actor: Option<UserId>,
        now_ms: i64,
    ) -> Result<EventBatch, EngineError> {
        let batch = EventBatch {
            seq: self.next_seq,
            caused_by: None,
            events,
        };
        self.commit(batch.clone(), None, actor, now_ms, None, None)
            .await?;
        Ok(batch)
    }

    async fn commit(
        &mut self,
        batch: EventBatch,
        intent_hash: Option<PayloadHash>,
        actor: Option<UserId>,
        at_ms: i64,
        pending: Option<&IntentEnvelope>,
        projected_id: Option<i64>,
    ) -> Result<(), EngineError> {
        let last = batch.last_seq();
        if !dnd_protocol::is_js_safe(last.0) {
            return Err(EngineError::SeqExhausted);
        }
        self.db
            .project_with_pending(
                &[BatchRecord {
                    batch: batch.clone(),
                    intent_hash,
                    actor,
                    at_ms,
                }],
                pending,
                projected_id,
            )
            .await?;
        evolve_all(&mut self.state, &batch.events);
        for event in &batch.events {
            if let Event::ChatMessagePosted { message } = event {
                self.chat.push_back(ChatMessageDto {
                    at_ms: Some(at_ms),
                    ..message.clone()
                });
                while self.chat.len() > CHAT_SNAPSHOT_LEN {
                    self.chat.pop_front();
                }
            }
        }
        self.next_seq = last.next();
        for event in &batch.events {
            // The same encoding `event_log::append` writes, so the chain follows stored bytes.
            if let Ok(bytes) = serde_json::to_string(event) {
                self.chain.extend(bytes.as_bytes());
            }
        }
        self.write_checkpoint_if_due(last, at_ms).await;
        Ok(())
    }

    /// Writes a journal checkpoint when the policy says so.
    ///
    /// A checkpoint is a recovery base, not data of the campaign: a failing write only drops the
    /// base, never the committed batch, so it is a warning instead of an error. Safe Mode never
    /// writes one — its state has rules removed in memory, and a checkpoint taken now would make
    /// that reduced state authoritative for the next open.
    async fn write_checkpoint_if_due(&self, last: Seq, at_ms: i64) {
        if self.safe_mode || !self.checkpoints.due(last) {
            return;
        }
        let checkpoint = StateCheckpoint::capture(&self.state, last, self.chain.clone());
        if let Err(error) = self
            .db
            .save_state_checkpoint(&checkpoint, at_ms, self.checkpoints.retention)
            .await
        {
            tracing::warn!(
                error = %error,
                seq = last.0,
                "journal checkpoint was not written; the batch is still committed"
            );
        }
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

/// Reports an execution that had to cancel waiting states (ADR-0052). Hitting the limit is a
/// rule bug, not a user error: the batch is still committed, but the event is worth investigating.
fn log_trace(intent: &'static str, trace: &ExecutionTrace) {
    if trace.limit_reached {
        tracing::warn!(
            intent,
            rounds = trace.rounds,
            stages = ?trace.stages,
            "resolution limit reached; waiting states were cancelled"
        );
    } else {
        tracing::trace!(intent, rounds = trace.rounds, stages = ?trace.stages, "intent resolved");
    }
}
