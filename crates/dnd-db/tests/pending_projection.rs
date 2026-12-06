//! The offline queue, projection and event receipt must commit or roll back together.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use dnd_db::{BatchRecord, CampaignDb, DbError, LocalUser};
use dnd_game_core::GameState;
use dnd_protocol::*;

fn envelope() -> IntentEnvelope {
    IntentEnvelope {
        intent_id: IntentId::new_v7(),
        expected_version: Some(Version(1)),
        ts_ms: 42,
        intent: Intent::UpdateCampaignMeta {
            name: Some("Renamed".into()),
            description: None,
            token_inspector: None,
            item_states: None,
            visibility: None,
        },
    }
}

fn record(envelope: &IntentEnvelope, seq: i64, events: Vec<Event>) -> BatchRecord {
    BatchRecord {
        batch: EventBatch {
            seq: Seq(seq),
            caused_by: Some(envelope.intent_id),
            events,
        },
        intent_hash: Some(envelope.payload_hash()),
        actor: None,
        at_ms: 50,
    }
}

async fn check_atomic_projection(already_queued: bool) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("campaign.sqlite");
    let gm = LocalUser {
        id: UserId::new_v7(),
        name: "GM".into(),
        role: Role::Gm,
    };
    let db = CampaignDb::create(&path, "Original", &gm, 0).await.unwrap();
    let envelope = envelope();
    let queued_id = if already_queued {
        Some(db.enqueue_pending_op(&envelope, 42).await.unwrap())
    } else {
        None
    };
    let before = db.load_state().await.unwrap();
    let queue_before = db.pending_ops().await.unwrap();
    let mut campaign = GameState::new("Renamed").campaign;
    campaign.version = Version(2);
    let update = Event::CampaignMetaUpdated {
        campaign: campaign.clone(),
    };
    let pending = if already_queued {
        None
    } else {
        Some(&envelope)
    };

    // Failure in a later batch rolls back earlier writes and the pending marker as well.
    // One intent produces exactly one batch, so the failing batch names its own intent: since
    // EV-2.2 a repeated intent_id is refused by the receipt primary key.
    let other = IntentEnvelope {
        intent_id: IntentId::new_v7(),
        ..envelope.clone()
    };
    let error = db
        .project_with_pending(
            &[
                record(&envelope, 1, vec![update.clone()]),
                record(&other, 2, vec![Event::Redacted]),
            ],
            pending,
            queued_id,
        )
        .await
        .unwrap_err();
    assert!(matches!(
        error,
        DbError::InvalidData {
            column: "event_log.event",
            ..
        }
    ));
    assert_eq!(db.load_state().await.unwrap(), before);
    assert_eq!(db.pending_ops().await.unwrap(), queue_before);
    assert!(!db.has_speculative_events().await.unwrap());
    assert!(
        db.accepted_intent(envelope.intent_id)
            .await
            .unwrap()
            .is_none()
    );
    // The receipt of the failing batch rolled back with it.
    assert!(db.accepted_intent(other.intent_id).await.unwrap().is_none());
    assert!(db.events_between(Seq(0), Seq(2)).await.unwrap().is_empty());

    db.project_with_pending(
        &[record(&envelope, 1, vec![update.clone()])],
        pending,
        queued_id,
    )
    .await
    .unwrap();
    db.close().await.unwrap();
    let (db, _) = CampaignDb::open(&path, 60).await.unwrap();
    assert_eq!(db.load_state().await.unwrap().0.campaign, campaign);
    assert!(db.has_speculative_events().await.unwrap());
    let queue = db.pending_ops().await.unwrap();
    assert_eq!(queue.len(), 1);
    assert_eq!(queue[0].envelope, envelope);
    assert!(queue[0].projected);
    if let Some(id) = queued_id {
        assert_eq!(queue[0].id, id);
    }
    let receipt = db
        .accepted_intent(envelope.intent_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(receipt.last_seq, Seq(1));
    assert_eq!(receipt.intent_hash, Some(envelope.payload_hash()));
    assert_eq!(
        db.events_between(Seq(0), Seq(2)).await.unwrap()[0].event,
        update
    );
    db.close().await.unwrap();
}

#[tokio::test]
async fn new_offline_operation_and_events_commit_together() {
    check_atomic_projection(false).await;
}

#[tokio::test]
async fn queued_operation_is_marked_projected_only_on_commit() {
    check_atomic_projection(true).await;
}
