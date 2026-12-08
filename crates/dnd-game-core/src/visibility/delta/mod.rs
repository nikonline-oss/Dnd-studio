//! Choose a batch or fresh snapshot without adding work to the cheap event path.

use dnd_protocol::{Event, EventBatch};

use super::PlayersSee;
use crate::state::GameState;
use cheap::cheap_event;
mod cheap;
mod payload;
mod policy;
mod resnapshot;

/// A batch as players receive it.
#[derive(Clone, Debug, PartialEq)]
pub enum ForPlayers {
    /// Same sequence numbers; hidden events are [`Event::Redacted`].
    Batch(EventBatch),
    /// Visibility changed in a way events cannot express: send a fresh snapshot.
    Resnapshot,
}

/// Whether `batch` might change what players can see. When it cannot (token drags, chat, fog —
/// the common case), [`filter_for_players`] decides event by event and never looks at `before`,
/// so the caller need not keep a copy of the state.
#[must_use]
pub fn may_change_visibility(batch: &EventBatch) -> bool {
    !batch.events.iter().all(|e| {
        matches!(
            e,
            Event::TokenMoved { .. }
                | Event::BoardNodeMoved { .. }
                | Event::ChatMessagePosted { .. }
                | Event::FogApplied { .. }
                | Event::FogReset { .. }
                | Event::GameTimeAdvanced { .. }
                | Event::CampaignMetaUpdated { .. }
                | Event::UserJoined { .. }
                | Event::CombatUpdated { .. }
                | Event::RollRequested { .. }
                | Event::RollRequestUpdated { .. }
                | Event::PluginStoreChanged { .. }
                | Event::PluginJournalRecorded { .. }
                | Event::PluginDiceRolled { .. }
                | Event::Redacted
        )
    })
}

/// Filters a committed batch using the same before/after boundaries and fast path.
#[must_use]
pub fn filter_for_players(before: &GameState, after: &GameState, batch: &EventBatch) -> ForPlayers {
    if resnapshot::before_fast_path(before, after, batch) {
        return ForPlayers::Resnapshot;
    }
    if !may_change_visibility(batch) {
        return ForPlayers::Batch(EventBatch {
            events: batch.events.iter().map(|e| cheap_event(after, e)).collect(),
            ..batch.clone()
        });
    }

    let was = PlayersSee::of(before);
    let now = PlayersSee::of(after);
    if resnapshot::after_index(before, after, &was, &now) {
        return ForPlayers::Resnapshot;
    }
    let events = batch
        .events
        .iter()
        .map(|event| {
            if policy::visible(after, &was, &now, event) {
                payload::public_event(after, event)
            } else {
                Event::Redacted
            }
        })
        .collect();
    ForPlayers::Batch(EventBatch {
        events,
        ..batch.clone()
    })
}
