//! Intent submission, recall and offline replay over the shared intent pipeline (EV1.3c).

use dnd_game_core::{Actor, ExecutionTrace, Recall, apply_traced};
use dnd_protocol::{EventBatch, Intent, IntentEnvelope, IntentOutcome, RejectReason};

use super::{CampaignEngine, EngineError};

impl CampaignEngine {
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
}

/// Reports an execution that had to cancel waiting states (ADR-0052). Hitting the limit is a
/// rule bug, not a user error: the batch is still committed, but the event is worth investigating.
pub(super) fn log_trace(intent: &'static str, trace: &ExecutionTrace) {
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
