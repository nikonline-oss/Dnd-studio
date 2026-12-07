//! Provisional projection of pending offline operations (EV1.3c).

use dnd_game_core::{Actor, apply_traced};
use dnd_protocol::EventBatch;

use super::submit::log_trace;
use super::{CampaignEngine, EngineError};

impl CampaignEngine {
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
}
