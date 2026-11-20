//! Expiry for the session task.

use std::sync::Arc;

use dnd_db::CampaignEngine;
use dnd_game_core::filter_for_players;
use tokio::sync::broadcast;

use crate::now_ms;

use super::Broadcast;
use super::replay::{Checkpoint, refresh_checkpoint};

/// Runs the engine's internal expiry command and broadcasts the committed batch (ADR-0056).
/// The pre-state is cloned only when something is actually due.
pub(super) async fn expire_and_broadcast(
    engine: &mut CampaignEngine,
    events: &broadcast::Sender<Arc<Broadcast>>,
    checkpoint: &mut Checkpoint,
) {
    let now = now_ms();
    if engine.next_deadline().is_none_or(|deadline| deadline > now) {
        return;
    }
    let before = engine.state().clone();
    match engine.expire_due(now).await {
        Ok(Some(batch)) => {
            refresh_checkpoint(engine, checkpoint);
            let players = filter_for_players(&before, engine.state(), &batch);
            // Expiry removes effects some players can see; a fresh view would also be correct,
            // but a filtered batch keeps the numbering and costs one event.
            let _ = events.send(Arc::new(Broadcast {
                full: batch,
                players,
                request_owners: Default::default(),
            }));
        }
        Ok(None) => {}
        Err(error) => tracing::warn!(%error, "real-time effect expiry failed"),
    }
}

#[cfg(test)]
mod expiry_tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;
    use dnd_db::{CampaignDb, LocalUser};
    use dnd_game_core::{IntentWindow, SplitMix64};
    use dnd_protocol::{
        EffectDuration, EffectId, Event, Role, TokenEffectDto, TokenId, UserId, Version,
    };

    fn effect(until_ts: i64) -> TokenEffectDto {
        TokenEffectDto {
            id: EffectId::new_v7(),
            token: TokenId::new_v7(),
            label: "Bless".into(),
            condition: None,
            resource: None,
            dice: None,
            heal: false,
            reveal: Vec::new(),
            duration: EffectDuration::RealTime { until_ts },
            version: Version::INITIAL,
        }
    }

    /// The session adapter turns a due deadline into a committed, broadcast batch (ADR-0056).
    #[tokio::test]
    async fn a_due_deadline_is_committed_and_broadcast_without_a_command() {
        let dir = tempfile::tempdir().unwrap();
        let gm = LocalUser {
            id: UserId::new_v7(),
            name: "GM".into(),
            role: Role::Gm,
        };
        let db = CampaignDb::create(&dir.path().join("campaign.sqlite"), "Timers", &gm, 0)
            .await
            .unwrap();
        let mut engine =
            CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(1)), 0)
                .await
                .unwrap();
        let now = now_ms();
        // One effect far in the future, one already overdue.
        engine
            .commit_events(
                vec![Event::TokenEffectApplied {
                    effect: effect(now + 60_000),
                }],
                Some(gm.id),
                0,
            )
            .await
            .unwrap();
        let (tx, mut rx) = broadcast::channel(4);
        let mut checkpoint = Some((engine.last_seq(), engine.state().clone()));

        // Nothing is due yet: no write, no broadcast.
        expire_and_broadcast(&mut engine, &tx, &mut checkpoint).await;
        assert!(rx.try_recv().is_err());
        assert_eq!(engine.state().effects.len(), 1);

        engine
            .commit_events(
                vec![Event::TokenEffectApplied {
                    effect: effect(now - 1),
                }],
                Some(gm.id),
                0,
            )
            .await
            .unwrap();
        let before = engine.last_seq();
        expire_and_broadcast(&mut engine, &tx, &mut checkpoint).await;
        let broadcast = rx.try_recv().expect("the expiry is broadcast");
        assert_eq!(broadcast.full.seq, before.next());
        assert!(
            broadcast
                .full
                .events
                .iter()
                .any(|event| matches!(event, Event::TokenEffectRemoved { expired: true, .. }))
        );
        assert_eq!(
            engine.state().effects.len(),
            1,
            "only the overdue effect is gone"
        );

        // A repeated signal produces nothing.
        expire_and_broadcast(&mut engine, &tx, &mut checkpoint).await;
        assert!(rx.try_recv().is_err());
        engine.close().await.unwrap();
    }
}
