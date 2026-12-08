//! The single ordinary commit shared by intents, offline projection and internal events (EV1.3c).

use dnd_game_core::evolve_all;
use dnd_protocol::{
    CHAT_SNAPSHOT_LEN, ChatMessageDto, Event, EventBatch, IntentEnvelope, PayloadHash, UserId,
};

use crate::campaign::BatchRecord;

use super::{CampaignEngine, EngineError};

impl CampaignEngine {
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

    /// Commits the facts one plugin run produced, naming the intent that caused them.
    ///
    /// The batch carries `caused_by = intent_id`, so the receipt is written in the same
    /// transaction even when the guest staged nothing: an accepted no-op survives a restart and a
    /// retry returns the stored outcome instead of running the guest again (ADR-0070). Everything
    /// else is the ordinary commit: one transaction before anyone is told.
    pub async fn commit_plugin_run(
        &mut self,
        envelope: &IntentEnvelope,
        events: Vec<Event>,
        actor: Option<UserId>,
        at_ms: i64,
    ) -> Result<EventBatch, EngineError> {
        let batch = EventBatch {
            seq: self.next_seq,
            caused_by: Some(envelope.intent_id),
            events,
        };
        self.commit(
            batch.clone(),
            Some(envelope.payload_hash()),
            actor,
            at_ms,
            None,
            None,
        )
        .await?;
        Ok(batch)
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

    pub(super) async fn commit(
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
}
