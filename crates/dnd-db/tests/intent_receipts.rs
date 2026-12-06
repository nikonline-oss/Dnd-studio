//! EV-2.2: a durable intent receipt, including for a batch that carries no events.
//!
//! The defect this closes: `accepted_intent` used to read `event_log`, so an accepted intent whose
//! batch was empty left no row and a retry after a restart executed it again. See ADR-0070.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use dnd_db::{BatchRecord, CAMPAIGN_MIGRATOR, CampaignDb, CampaignEngine, DbError, LocalUser};
use dnd_game_core::{Actor, IntentWindow, SplitMix64};
use dnd_protocol::*;

async fn campaign(dir: &std::path::Path) -> (CampaignDb, LocalUser) {
    let gm = LocalUser {
        id: UserId::new_v7(),
        name: "GM".into(),
        role: Role::Gm,
    };
    let db = CampaignDb::create(&dir.join("campaign.sqlite"), "Receipts", &gm, 0)
        .await
        .unwrap();
    (db, gm)
}

fn envelope(intent: Intent) -> IntentEnvelope {
    IntentEnvelope {
        intent_id: IntentId::new_v7(),
        expected_version: None,
        ts_ms: 10,
        intent,
    }
}

fn create_map(map: MapId) -> IntentEnvelope {
    envelope(Intent::CreateMap {
        id: map,
        name: "Cave".into(),
        description: String::new(),
        background_asset_id: None,
        width: 4000,
        height: 3000,
        grid: Grid::default(),
        visible_to_players: true,
    })
}

/// A batch with no events whose intent is nevertheless accepted.
fn empty_batch(envelope: &IntentEnvelope, seq: i64, at_ms: i64) -> BatchRecord {
    BatchRecord {
        batch: EventBatch {
            seq: Seq(seq),
            caused_by: Some(envelope.intent_id),
            events: Vec::new(),
        },
        intent_hash: Some(envelope.payload_hash()),
        actor: None,
        at_ms,
    }
}

#[tokio::test]
async fn an_empty_batch_records_a_receipt_and_keeps_the_sequence() {
    let dir = tempfile::tempdir().unwrap();
    let (db, _gm) = campaign(dir.path()).await;
    let accepted = envelope(Intent::UpdateCampaignMeta {
        name: Some("Same".into()),
        description: None,
        token_inspector: None,
        item_states: None,
        visibility: None,
    });
    db.project(&[empty_batch(&accepted, 1, 10)]).await.unwrap();

    let receipt = db.accepted_intent(accepted.intent_id).await.unwrap();
    let receipt = receipt.expect("an accepted no-op must leave a receipt");
    assert_eq!(
        receipt.last_seq,
        Seq(0),
        "an empty batch does not consume a seq"
    );
    assert_eq!(receipt.intent_hash, Some(accepted.payload_hash()));
    assert_eq!(receipt.at_ms, 10);
    assert_eq!(db.last_seq().await.unwrap(), Seq(0));
    assert!(db.events_between(Seq(0), Seq(10)).await.unwrap().is_empty());
}

#[tokio::test]
async fn a_no_op_receipt_is_remembered_after_a_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let (db, gm) = campaign(dir.path()).await;
    let window = IntentWindow::DEFAULT;
    let mut engine = CampaignEngine::load(db, window, Box::new(SplitMix64::new(1)), 0)
        .await
        .unwrap();
    // A real intent first, so the receipt points at a non-zero sequence.
    let create = create_map(MapId::new_v7());
    engine
        .submit(
            &create,
            &Actor {
                user_id: gm.id,
                role: gm.role,
            },
            0,
        )
        .await
        .unwrap();
    let folder = dir.path().to_owned();
    engine.close().await.unwrap();

    // Record an accepted no-op the way the executable pipeline will once it exists.
    let (db, _report) = CampaignDb::open(&folder.join("campaign.sqlite"), 0)
        .await
        .unwrap();
    let no_op = envelope(Intent::UpdateCampaignMeta {
        name: Some("Same".into()),
        description: None,
        token_inspector: None,
        item_states: None,
        visibility: None,
    });
    let next = db.last_seq().await.unwrap().next();
    db.project(&[empty_batch(&no_op, next.0, 20)])
        .await
        .unwrap();
    db.close().await.unwrap();

    let gm = LocalUser {
        id: gm.id,
        name: gm.name,
        role: gm.role,
    };
    let (db, _report) = CampaignDb::open(&folder.join("campaign.sqlite"), 0)
        .await
        .unwrap();
    let state_before = db.load_state().await.unwrap();
    let mut reopened = CampaignEngine::load(db, window, Box::new(SplitMix64::new(1)), 30)
        .await
        .unwrap();
    let (outcome, batch) = reopened
        .submit(
            &no_op,
            &Actor {
                user_id: gm.id,
                role: gm.role,
            },
            30,
        )
        .await
        .unwrap();
    // An empty batch keeps the sequence: the receipt points at the event before it.
    assert_eq!(
        outcome,
        IntentOutcome::Accepted {
            seq: Seq(next.0 - 1)
        }
    );
    assert!(batch.is_none(), "a repeat must not execute again");
    let state_after = reopened.state();
    assert_eq!(state_after.campaign.name, state_before.0.campaign.name);
    assert_eq!(reopened.last_seq(), state_before.1);
}

#[tokio::test]
async fn legacy_event_rows_are_backfilled_into_receipts() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("legacy.sqlite");
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .create_if_missing(true)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    CAMPAIGN_MIGRATOR.run_to(28, &pool).await.unwrap();
    let intent = IntentId::new_v7().to_string();
    let hash = "a".repeat(64);
    // Two rows for one intent: the later `seq` owns the receipt. One row has no hash at all
    // (written before migration 0004).
    for (seq, row_hash, at) in [
        (1_i64, Some(hash.as_str()), 100_i64),
        (2, Some(hash.as_str()), 105),
    ] {
        sqlx::query(
            "INSERT INTO event_log (seq, intent_id, intent_hash, event, created_at) \
             VALUES (?, ?, ?, '{\"Redacted\":null}', ?)",
        )
        .bind(seq)
        .bind(&intent)
        .bind(row_hash)
        .bind(at)
        .execute(&pool)
        .await
        .unwrap();
    }
    sqlx::query(
        "INSERT INTO event_log (seq, intent_id, intent_hash, event, created_at) \
         VALUES (3, ?, NULL, '{\"Redacted\":null}', 110)",
    )
    .bind(IntentId::new_v7().to_string())
    .execute(&pool)
    .await
    .unwrap();

    dnd_db::migrate(&pool, &CAMPAIGN_MIGRATOR).await.unwrap();

    let (last_seq, stored_hash, at_ms): (i64, Option<String>, i64) = sqlx::query_as(
        "SELECT last_seq, intent_hash, at_ms FROM intent_receipt WHERE intent_id = ?",
    )
    .bind(&intent)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (last_seq, at_ms),
        (2, 105),
        "the receipt follows the highest seq"
    );
    assert_eq!(stored_hash.as_deref(), Some(hash.as_str()));

    let legacy: Option<String> =
        sqlx::query_scalar("SELECT intent_hash FROM intent_receipt WHERE last_seq = 3")
            .fetch_optional(&pool)
            .await
            .unwrap()
            .flatten();
    assert_eq!(legacy, None, "a pre-hash row keeps a NULL hash");
    pool.close().await;
}

#[tokio::test]
async fn a_failing_receipt_insert_rolls_back_the_event_and_the_projection() {
    let dir = tempfile::tempdir().unwrap();
    let (db, _gm) = campaign(dir.path()).await;
    let create = create_map(MapId::new_v7());
    let Intent::CreateMap { id, .. } = create.intent else {
        unreachable!()
    };
    db.project(&[BatchRecord {
        batch: EventBatch {
            seq: Seq(1),
            caused_by: Some(create.intent_id),
            events: vec![Event::MapCreated {
                map: dnd_protocol::MapDto {
                    id,
                    name: "Cave".into(),
                    description: String::new(),
                    background_asset_id: None,
                    width: 4000,
                    height: 3000,
                    grid: Grid::default(),
                    visible_to_players: true,
                    version: Version(1),
                },
            }],
        },
        intent_hash: Some(create.payload_hash()),
        actor: None,
        at_ms: 10,
    }])
    .await
    .unwrap();
    let before = db.load_state().await.unwrap();
    assert_eq!(before.1, Seq(1));

    // Make only the receipt insert fail: the event insert must not survive without it.
    sqlx::query(
        "CREATE TRIGGER fail_receipt BEFORE INSERT ON intent_receipt \
         BEGIN SELECT RAISE(ABORT, 'receipt full'); END",
    )
    .execute(db.pool())
    .await
    .unwrap();
    let second = create_map(MapId::new_v7());
    let error = db
        .project(&[BatchRecord {
            batch: EventBatch {
                seq: Seq(2),
                caused_by: Some(second.intent_id),
                events: Vec::new(),
            },
            intent_hash: Some(second.payload_hash()),
            actor: None,
            at_ms: 20,
        }])
        .await
        .unwrap_err();
    assert!(
        matches!(error, DbError::Sqlx(_)),
        "a failed insert is a storage error"
    );
    assert_eq!(db.last_seq().await.unwrap(), Seq(1));
    assert!(
        db.accepted_intent(second.intent_id)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(db.load_state().await.unwrap().0.maps.len(), 1);
}

#[tokio::test]
async fn service_batches_without_an_intent_write_no_receipt() {
    let dir = tempfile::tempdir().unwrap();
    let (db, gm) = campaign(dir.path()).await;
    let mut engine =
        CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(1)), 0)
            .await
            .unwrap();
    // A reconnect join produces no events and names no intent.
    let batch = engine
        .commit_events(Vec::new(), Some(gm.id), 5)
        .await
        .unwrap();
    assert!(batch.events.is_empty());
    assert_eq!(batch.seq, Seq(1));
    assert_eq!(engine.last_seq(), Seq(0));
    let db = engine.db();
    let receipts: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM intent_receipt")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(receipts, 0);
}

#[tokio::test]
async fn the_window_is_ordered_by_arrival_so_fresh_no_ops_are_not_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let (db, _gm) = campaign(dir.path()).await;
    let mut received = Vec::new();
    for (index, at_ms) in [(0, 100_i64), (1, 200), (2, 300)] {
        let intent = envelope(Intent::UpdateCampaignMeta {
            name: Some("Same".into()),
            description: None,
            token_inspector: None,
            item_states: None,
            visibility: None,
        });
        // All three no-ops share `last_seq` 0; only arrival time separates them.
        db.project(&[empty_batch(&intent, 1, at_ms)]).await.unwrap();
        received.push((intent.intent_id, at_ms, index));
    }
    let window = db.recent_intents(2, 0).await.unwrap();
    let ids: Vec<IntentId> = window.iter().map(|row| row.intent_id).collect();
    assert_eq!(
        ids,
        [received[1].0, received[2].0],
        "the two newest by at_ms, oldest first"
    );
    assert_eq!(window[0].at_ms, 200);
    assert_eq!(window[1].at_ms, 300);
}

#[tokio::test]
async fn a_receipt_is_append_only() {
    let dir = tempfile::tempdir().unwrap();
    let (db, _gm) = campaign(dir.path()).await;
    let intent = envelope(Intent::UpdateCampaignMeta {
        name: Some("Same".into()),
        description: None,
        token_inspector: None,
        item_states: None,
        visibility: None,
    });
    db.project(&[empty_batch(&intent, 1, 10)]).await.unwrap();
    let update = sqlx::query("UPDATE intent_receipt SET last_seq = 5 WHERE intent_id = ?")
        .bind(intent.intent_id.to_string())
        .execute(db.pool())
        .await;
    assert!(update.is_err(), "a receipt must never be rewritten");
}

#[tokio::test]
async fn a_second_batch_for_the_same_intent_fails_instead_of_overwriting() {
    let dir = tempfile::tempdir().unwrap();
    let (db, _gm) = campaign(dir.path()).await;
    let intent = envelope(Intent::UpdateCampaignMeta {
        name: Some("Same".into()),
        description: None,
        token_inspector: None,
        item_states: None,
        visibility: None,
    });
    db.project(&[empty_batch(&intent, 1, 10)]).await.unwrap();
    let error = db
        .project(&[empty_batch(&intent, 1, 20)])
        .await
        .unwrap_err();
    assert!(
        matches!(error, DbError::Sqlx(_)),
        "a duplicate receipt is refused"
    );
    let receipt = db.accepted_intent(intent.intent_id).await.unwrap().unwrap();
    assert_eq!(receipt.at_ms, 10, "the first outcome stays");
}
