//! The undo/rebuild path: audit, journal append, pruning and projection rebuild (EV1.3c).

use dnd_game_core::Actor;
use dnd_game_core::void_policy::{SceneBoundary, VoidDecision, VoidRequest, evaluate};
use dnd_protocol::{
    CHAT_SNAPSHOT_LEN, Event, EventBatch, IntentEnvelope, IntentOutcome, PayloadHash, RejectReason,
    Seq,
};

use crate::campaign::BatchRecord;

use super::{CampaignEngine, EngineError};

impl CampaignEngine {
    /// The undo path: authorise against the journal, write the audit event, rebuild (ADR-0073).
    #[allow(clippy::too_many_arguments)]
    pub(super) async fn submit_void(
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
}
