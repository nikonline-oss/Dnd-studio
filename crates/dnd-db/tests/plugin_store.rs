//! Authoritative store facts use the existing journal transaction, load and replay paths.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use dnd_db::{BatchRecord, CAMPAIGN_MIGRATOR, CampaignDb, CampaignEngine, DbError, LocalUser};
use dnd_game_core::{Actor, IntentWindow, SplitMix64, state_hash};
use dnd_protocol::{plugin_store::*, *};
use serde_json::{Value, json};
use std::collections::BTreeSet;

async fn engine(dir: &std::path::Path) -> (CampaignEngine, LocalUser) {
    let gm = LocalUser {
        id: UserId::new_v7(),
        name: "GM".into(),
        role: Role::Gm,
    };
    let db = CampaignDb::create(&dir.join("campaign.sqlite"), "Store", &gm, 0)
        .await
        .unwrap();
    let engine = CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(1)), 0)
        .await
        .unwrap();
    (engine, gm)
}
fn set(key: &str, value: Value) -> PluginStoreChange {
    PluginStoreChange::Set {
        key: key.into(),
        value,
    }
}
fn delete(key: &str) -> PluginStoreChange {
    PluginStoreChange::Delete { key: key.into() }
}
fn store(changes: Vec<PluginStoreChange>) -> Event {
    Event::PluginStoreChanged {
        plugin_sha256: "a".repeat(64),
        changes,
    }
}
fn journal(namespace: char, count: usize) -> Event {
    Event::PluginJournalRecorded {
        plugin_sha256: namespace.to_string().repeat(64),
        records: vec![
            PluginJournalRecord {
                kind: "note".into(),
                payload: json!({"private": true})
            };
            count
        ],
    }
}
fn invoke() -> IntentEnvelope {
    IntentEnvelope {
        intent_id: IntentId::new_v7(),
        expected_version: None,
        ts_ms: 0,
        intent: Intent::InvokePluginEntrypoint {
            plugin_id: "source".into(),
            entrypoint: "server".into(),
            input: "{}".into(),
            expected_archive_sha256: "a".repeat(64),
        },
    }
}
async fn count(db: &CampaignDb, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(db.pool()).await.unwrap()
}

#[tokio::test]
async fn null_delete_restart_checkpoints_and_uninstall_share_the_same_state() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = engine(dir.path()).await;
    engine
        .commit_events(
            vec![
                store(vec![set("a", json!(null)), set("b", json!({"z":2,"a":1}))]),
                journal('a', 1),
            ],
            Some(gm.id),
            1,
        )
        .await
        .unwrap();
    assert_eq!(
        engine.state().plugin_store[&"a".repeat(64)]["a"],
        Value::Null
    );
    // Uninstall is independent of historical store ownership, including an already absent plugin.
    engine
        .commit_events(
            vec![Event::PluginUninstalled {
                id: "source".into(),
            }],
            Some(gm.id),
            2,
        )
        .await
        .unwrap();
    assert_eq!(engine.state().plugin_store.len(), 1);
    let checkpoint = dnd_game_core::StateCheckpoint::capture(
        engine.state(),
        engine.last_seq(),
        engine.db().journal_chain().await.unwrap(),
    );
    engine
        .db()
        .save_state_checkpoint(&checkpoint, 3, 3)
        .await
        .unwrap();
    assert_eq!(
        engine
            .db()
            .latest_state_checkpoint()
            .await
            .unwrap()
            .unwrap()
            .state
            .plugin_store,
        engine.state().plugin_store
    );
    for key in ["a", "b", "absent"] {
        engine
            .commit_events(vec![store(vec![delete(key)])], None, 4)
            .await
            .unwrap();
    }
    let expected = state_hash(engine.state());
    assert!(engine.state().plugin_store.is_empty());
    let last = engine.last_seq();
    engine.close().await.unwrap();
    let (db, _) = CampaignDb::open(&dir.path().join("campaign.sqlite"), 5)
        .await
        .unwrap();
    let (loaded, seq) = db.load_state().await.unwrap();
    assert_eq!(seq, last);
    assert_eq!(state_hash(&loaded), expected);
    assert!(loaded.plugin_store.is_empty());
    db.close().await.unwrap();
}

#[tokio::test]
async fn an_invalid_final_namespace_rolls_back_receipt_pending_and_earlier_projection_writes() {
    let dir = tempfile::tempdir().unwrap();
    let (engine, gm) = engine(dir.path()).await;
    let env = invoke();
    let original = engine.state().clone();
    let mut renamed = original.campaign.clone();
    renamed.name = "Must roll back".into();
    // Each event is well-formed; the second event would put this namespace over its final quota.
    let first: Vec<_> = (0..MAX_PLUGIN_KEYS)
        .map(|n| set(&format!("k{n:04}"), json!(0)))
        .collect();
    let batch = EventBatch {
        seq: Seq(1),
        caused_by: Some(env.intent_id),
        events: vec![
            Event::CampaignMetaUpdated { campaign: renamed },
            store(first),
            store(vec![set("extra", json!(1))]),
        ],
    };
    let error = engine
        .db()
        .project_with_pending(
            &[BatchRecord {
                batch,
                intent_hash: Some(env.payload_hash()),
                actor: Some(gm.id),
                at_ms: 1,
            }],
            Some(&env),
            None,
        )
        .await
        .unwrap_err();
    assert!(matches!(error, DbError::InvalidData { .. }));
    assert!(
        engine
            .db()
            .accepted_intent(env.intent_id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(engine.db().pending_ops().await.unwrap().is_empty());
    assert_eq!(
        count(engine.db(), "SELECT COUNT(*) FROM event_log").await,
        0
    );
    assert_eq!(
        count(engine.db(), "SELECT COUNT(*) FROM plugin_store").await,
        0
    );
    assert_eq!(engine.db().load_state().await.unwrap().0, original);
    assert_eq!(engine.last_seq(), Seq(0));
    engine.close().await.unwrap();
}

#[tokio::test]
async fn a_database_failure_mid_store_keeps_memory_disk_sequence_and_chain_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, _) = engine(dir.path()).await;
    let original = engine.state().clone();
    let head = engine.journal_head();
    sqlx::query("CREATE TRIGGER fail_plugin_store BEFORE INSERT ON plugin_store WHEN NEW.key = 'z' BEGIN SELECT RAISE(ABORT, 'disk full'); END")
        .execute(engine.db().pool()).await.unwrap();
    let events = vec![
        store(vec![set("a", json!(null)), set("z", json!(7))]),
        journal('a', 1),
    ];
    assert!(engine.commit_events(events.clone(), None, 1).await.is_err());
    assert_eq!(engine.state(), &original);
    assert_eq!(engine.last_seq(), Seq(0));
    assert_eq!(engine.journal_head(), head);
    assert_eq!(
        count(engine.db(), "SELECT COUNT(*) FROM event_log").await,
        0
    );
    assert_eq!(
        count(engine.db(), "SELECT COUNT(*) FROM plugin_store").await,
        0
    );
    sqlx::query("DROP TRIGGER fail_plugin_store")
        .execute(engine.db().pool())
        .await
        .unwrap();
    let batch = engine.commit_events(events, None, 2).await.unwrap();
    assert_eq!(batch.seq, Seq(1));
    assert_eq!(engine.state().plugin_store[&"a".repeat(64)].len(), 2);
    engine.close().await.unwrap();
}

#[tokio::test]
async fn malformed_facts_and_corrupt_persisted_rows_fail_closed() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, _) = engine(dir.path()).await;
    for event in [
        store(vec![set("Bad", json!(0))]),
        store(vec![set("a", json!(1.5))]),
        store(vec![delete("z"), delete("a")]),
        Event::PluginStoreChanged {
            plugin_sha256: "G".repeat(64),
            changes: vec![],
        },
        Event::PluginJournalRecorded {
            plugin_sha256: "a".repeat(64),
            records: vec![PluginJournalRecord {
                kind: "Core.Event".into(),
                payload: json!(null),
            }],
        },
    ] {
        assert!(engine.commit_events(vec![event], None, 1).await.is_err());
        assert_eq!(engine.last_seq(), Seq(0));
    }
    sqlx::query("INSERT INTO plugin_store (plugin_sha256, key, value, updated_at) VALUES (?, 'bad', '9007199254740992', 0)")
        .bind("a".repeat(64)).execute(engine.db().pool()).await.unwrap();
    assert!(matches!(
        engine.db().load_state().await.unwrap_err(),
        DbError::InvalidData { .. }
    ));
    engine.close().await.unwrap();
}

#[tokio::test]
async fn rebuild_and_void_reproduce_store_facts_without_executing_a_plugin() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = engine(dir.path()).await;
    engine
        .commit_events(
            vec![store(vec![set("a", json!(1))]), journal('a', 1)],
            Some(gm.id),
            1,
        )
        .await
        .unwrap();
    let later = engine
        .commit_events(
            vec![store(vec![set("a", json!(2)), set("b", json!(3))])],
            Some(gm.id),
            2,
        )
        .await
        .unwrap();
    let expected = state_hash(engine.state());
    engine.rebuild_projection(&BTreeSet::new()).await.unwrap();
    assert_eq!(state_hash(engine.state()), expected);
    let env = IntentEnvelope {
        intent: Intent::VoidBatch {
            target_seq: later.seq,
            last_seq: later.last_seq(),
            reason: "Undo store edit".into(),
            retroactive: true,
        },
        ..invoke()
    };
    let (outcome, _) = engine
        .submit(
            &env,
            &Actor {
                user_id: gm.id,
                role: gm.role,
            },
            3,
        )
        .await
        .unwrap();
    assert!(matches!(outcome, IntentOutcome::Accepted { .. }));
    assert_eq!(
        engine.state().plugin_store[&"a".repeat(64)],
        [("a".into(), json!(1))].into()
    );
    assert_eq!(
        count(engine.db(), "SELECT COUNT(*) FROM event_log").await,
        4
    );
    engine.close().await.unwrap();
}

#[tokio::test]
async fn batch_limits_span_split_events_and_namespaces_but_reset_between_batch_records() {
    let dir = tempfile::tempdir().unwrap();
    let (engine, _) = engine(dir.path()).await;
    let record = |seq, events| BatchRecord {
        batch: EventBatch {
            seq: Seq(seq),
            caused_by: None,
            events,
        },
        intent_hash: None,
        actor: None,
        at_ms: 1,
    };
    assert!(
        engine
            .db()
            .project(&[record(1, vec![journal('a', 129), journal('b', 129)])])
            .await
            .is_err()
    );
    assert_eq!(
        count(engine.db(), "SELECT COUNT(*) FROM event_log").await,
        0
    );
    engine
        .db()
        .project(&[
            record(1, vec![journal('a', 200)]),
            record(2, vec![journal('b', 200)]),
        ])
        .await
        .unwrap();
    engine
        .db()
        .rebuild_projection(&BTreeSet::new())
        .await
        .unwrap();
    assert_eq!(
        count(engine.db(), "SELECT COUNT(*) FROM event_log").await,
        2
    );
    engine.close().await.unwrap();
}

#[tokio::test]
async fn rebuild_uses_original_batch_markers_for_surviving_plugin_facts() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, _) = engine(dir.path()).await;
    engine
        .commit_events(vec![store(vec![set("kept", json!(1))])], None, 1)
        .await
        .unwrap();
    for (seq, event) in [(2_i64, journal('a', 129)), (3, journal('b', 129))] {
        sqlx::query(
            "INSERT INTO event_log (seq, event, created_at, batch_seq) VALUES (?, ?, 2, 2)",
        )
        .bind(seq)
        .bind(serde_json::to_string(&event).unwrap())
        .execute(engine.db().pool())
        .await
        .unwrap();
    }
    // Individually valid facts are over budget as their original batch. Clearing tables rolls back.
    assert!(
        engine
            .db()
            .rebuild_projection(&BTreeSet::new())
            .await
            .is_err()
    );
    assert_eq!(
        engine.db().load_state().await.unwrap().0.plugin_store,
        engine.state().plugin_store
    );
    // A void leaves only 129 surviving records of that same batch; never regroup as a new one.
    engine
        .db()
        .rebuild_projection(&[Seq(3)].into())
        .await
        .unwrap();
    engine.close().await.unwrap();
}

#[tokio::test]
async fn previous_schema_is_backed_up_before_old_checkpoints_are_invalidated() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.sqlite");
    let pool = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new()
            .filename(&path)
            .create_if_missing(true),
    )
    .await
    .unwrap();
    CAMPAIGN_MIGRATOR.run_to(30, &pool).await.unwrap();
    sqlx::query("INSERT INTO campaign_meta (key,value) VALUES ('campaign.name','Old')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO state_checkpoint (seq,state_format,state_hash,prefix_hash,state,created_at) VALUES (0,1,?,?,'{}',0)")
        .bind("a".repeat(64)).bind("b".repeat(64)).execute(&pool).await.unwrap();
    let env = IntentEnvelope {
        intent: Intent::CloseScene {},
        ..invoke()
    };
    let event = serde_json::to_string(&Event::SceneEnded {
        by: UserId::new_v7(),
    })
    .unwrap();
    sqlx::query("INSERT INTO event_log (seq,event,created_at,batch_seq) VALUES (1,?,0,1)")
        .bind(&event)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO intent_receipt (intent_id,intent_hash,last_seq,at_ms) VALUES (?,?,1,0)",
    )
    .bind(env.intent_id.to_string())
    .bind(env.payload_hash().to_hex())
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO pending_ops (intent,created_at) VALUES (?,0)")
        .bind(serde_json::to_string(&env).unwrap())
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;
    let (db, report) = CampaignDb::open(&path, 1).await.unwrap();
    let backup = report.pre_migration_backup.unwrap();
    let old = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new()
            .filename(backup)
            .read_only(true),
    )
    .await
    .unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT state_format FROM state_checkpoint")
            .fetch_one(&old)
            .await
            .unwrap(),
        1
    );
    assert!(db.latest_state_checkpoint().await.unwrap().is_none());
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT event FROM event_log")
            .fetch_one(db.pool())
            .await
            .unwrap(),
        event
    );
    assert!(db.accepted_intent(env.intent_id).await.unwrap().is_some());
    assert_eq!(db.pending_ops().await.unwrap().len(), 1);
    let (state, seq) = db.load_state().await.unwrap();
    assert_eq!(state.campaign.name, "Old");
    assert_eq!(seq, Seq(1));
    assert!(state.plugin_store.is_empty());
    old.close().await;
    db.close().await.unwrap();
}

#[tokio::test]
async fn normal_precondition_and_offline_submit_never_execute_the_provisional_intent() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = engine(dir.path()).await;
    for role in [Role::Gm, Role::CoGm, Role::Player, Role::Spectator] {
        let actor = Actor {
            user_id: gm.id,
            role,
        };
        for path in 0..3 {
            // Each entrypoint must reach its own decision, rather than replay the prior refusal.
            let env = invoke();
            let (outcome, batch) = match path {
                0 => engine.submit(&env, &actor, 1).await,
                1 => {
                    engine
                        .submit_with_precondition(&env, &actor, 1, Ok(()))
                        .await
                }
                _ => engine.submit_offline(&env, &actor, 1).await,
            }
            .unwrap();
            assert!(matches!(outcome, IntentOutcome::Rejected { .. }));
            assert!(batch.is_none());
            assert!(
                engine
                    .db()
                    .accepted_intent(env.intent_id)
                    .await
                    .unwrap()
                    .is_none()
            );
        }
    }
    let env = invoke();
    engine.db().enqueue_pending_op(&env, 1).await.unwrap();
    engine
        .materialize_pending(
            &Actor {
                user_id: gm.id,
                role: gm.role,
            },
            2,
        )
        .await
        .unwrap();
    assert_eq!(engine.last_seq(), Seq(0));
    assert!(engine.state().plugin_store.is_empty());
    assert_eq!(
        count(engine.db(), "SELECT COUNT(*) FROM event_log").await,
        0
    );
    assert!(!engine.db().pending_ops().await.unwrap()[0].projected);
    engine.close().await.unwrap();
}
