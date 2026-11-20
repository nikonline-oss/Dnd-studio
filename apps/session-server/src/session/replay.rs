//! Replay for the session task.

use dnd_db::{CampaignEngine, StoredEvent};
use dnd_game_core::{ForPlayers, GameState, evolve, filter_for_players, sees_everything};
use dnd_protocol::{Event, EventBatch, Role, Seq, UserId};

use super::{Broadcast, DELTA_WINDOW, MAX_DELTA_BYTES};

use super::audience::{personal_events, request_owners};

pub(super) type Checkpoint = Option<(Seq, GameState)>;

/// Keeps the replay base within the delta window (ADR-0053): cloning once per window beats
/// cloning once per command, and the delta itself is bounded by the same window.
pub(super) fn refresh_checkpoint(engine: &CampaignEngine, checkpoint: &mut Checkpoint) {
    let now = engine.last_seq();
    let stale = checkpoint
        .as_ref()
        .is_none_or(|(seq, _)| now.0.saturating_sub(seq.0) > DELTA_WINDOW);
    if stale {
        *checkpoint = Some((now, engine.state().clone()));
    }
}

/// What one recipient missed since `from`, built from the event log and the replay checkpoint
/// (ADR-0053). `None` means the caller must send a snapshot: the history is too old, the
/// checkpoint is behind the request, or the recipient's access changed in between.
pub(super) async fn delta(
    engine: &CampaignEngine,
    checkpoint: Option<&(Seq, GameState)>,
    from: Seq,
    role: Role,
    user: Option<UserId>,
) -> Option<EventBatch> {
    let now = engine.last_seq();
    if from > now {
        return None;
    }
    let start = from.next();
    if start > now {
        return Some(EventBatch {
            seq: start,
            caused_by: None,
            events: Vec::new(),
        });
    }
    let (base_seq, base) = checkpoint?;
    if from < *base_seq || now.0.saturating_sub(from.0) > DELTA_WINDOW {
        return None;
    }
    let stored = engine.db().events_between(*base_seq, now).await.ok()?;
    let mut state = base.clone();
    for stored_event in stored.iter().filter(|event| event.seq <= from) {
        evolve(&mut state, &stored_event.event);
    }
    let mut out: Vec<Event> = Vec::new();
    for batch in group_batches(
        stored
            .into_iter()
            .filter(|event| event.seq > from)
            .collect::<Vec<_>>(),
    ) {
        let before = state;
        let mut after = before.clone();
        dnd_game_core::evolve_all(&mut after, &batch.events);
        if sees_everything(role) {
            out.extend(batch.events.iter().cloned());
        } else {
            match filter_for_players(&before, &after, &batch) {
                ForPlayers::Batch(filtered) => {
                    let owner = user?;
                    let request_owners = request_owners(&after, &batch);
                    let broadcast = Broadcast {
                        full: batch.clone(),
                        players: ForPlayers::Batch(filtered.clone()),
                        request_owners,
                    };
                    let personal = personal_events(&filtered, &broadcast, role, owner);
                    out.extend(personal.events);
                }
                // Access changed in between: patches cannot express it, the client needs a view.
                ForPlayers::Resnapshot => return None,
            }
        }
        state = after;
    }
    let batch = EventBatch {
        seq: start,
        caused_by: None,
        events: out,
    };
    // Replaying is only worth it while it is smaller than the view it replaces.
    let size = serde_json::to_vec(&batch).map(|bytes| bytes.len()).ok()?;
    (size <= MAX_DELTA_BYTES).then_some(batch)
}

/// Stored events as the batches they were committed in. The boundary comes from `batch_seq`
/// (ADR-0053); a row written before that column existed is its own batch, which can only make the
/// replay more conservative — never reveal what was hidden.
fn group_batches(events: Vec<StoredEvent>) -> Vec<EventBatch> {
    let mut batches: Vec<EventBatch> = Vec::new();
    for stored in events {
        let starts_new = match batches.last() {
            None => true,
            Some(batch) => match stored.batch {
                Some(batch_seq) => batch_seq != batch.seq,
                None => true,
            },
        };
        if starts_new {
            batches.push(EventBatch {
                seq: stored.batch.unwrap_or(stored.seq),
                caused_by: None,
                events: vec![stored.event],
            });
        } else if let Some(batch) = batches.last_mut() {
            batch.events.push(stored.event);
        }
    }
    batches
}

#[cfg(test)]
mod delta_tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;
    use dnd_protocol::{ChatMessageDto, ChatMessageId};

    fn event(n: i64) -> Event {
        Event::ChatMessagePosted {
            message: ChatMessageDto {
                id: ChatMessageId::new_v7(),
                kind: dnd_protocol::ChatKind::Text,
                sender: None,
                sender_name: "GM".into(),
                body: format!("{n}"),
                roll: None,
                system: None,
                visibility: dnd_protocol::ChatVisibility::All,
                at_ms: None,
                related_characters: Vec::new(),
            },
        }
    }

    #[test]
    fn batches_follow_the_stored_boundary_not_just_consecutive_seq() {
        let batches = group_batches(vec![
            StoredEvent {
                seq: Seq(5),
                batch: Some(Seq(5)),
                event: event(5),
            },
            StoredEvent {
                seq: Seq(6),
                batch: Some(Seq(5)),
                event: event(6),
            },
            // A separate commit: consecutive numbers, another batch.
            StoredEvent {
                seq: Seq(7),
                batch: Some(Seq(7)),
                event: event(7),
            },
        ]);
        assert_eq!(batches.len(), 2);
        assert_eq!(batches[0].seq, Seq(5));
        assert_eq!(batches[0].events.len(), 2);
        assert_eq!(batches[1].seq, Seq(7));
    }

    #[test]
    fn rows_without_a_recorded_boundary_are_their_own_batches() {
        let batches = group_batches(vec![
            StoredEvent {
                seq: Seq(5),
                batch: None,
                event: event(5),
            },
            StoredEvent {
                seq: Seq(6),
                batch: None,
                event: event(6),
            },
        ]);
        assert_eq!(
            batches.len(),
            2,
            "a guess could hide or reveal the wrong thing"
        );
        assert_eq!(batches[0].seq, Seq(5));
        assert_eq!(batches[1].seq, Seq(6));
    }
}

#[cfg(test)]
#[path = "../session_replay_tests.rs"]
mod private_request_tests;
