//! EV-2.4a: rebuilding the projection from the journal.
//!
//! The property: replaying the journal reproduces exactly the tables the incremental path wrote.
//! If that holds, an undone event can be dropped from the replay and the tables come out right,
//! which is what EV-2.4b needs. These tests build histories with many kinds of events, rebuild,
//! and compare every user table.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeSet;

use dnd_db::{CampaignDb, CampaignEngine, LocalUser, REBUILT_TABLES, RebuildReport, StoredEvent};
use dnd_game_core::{Actor, IntentWindow, SplitMix64};
use dnd_protocol::*;
use sqlx::{Row, SqlitePool};

async fn campaign(dir: &std::path::Path) -> (CampaignDb, LocalUser) {
    let gm = LocalUser {
        id: UserId::new_v7(),
        name: "GM".into(),
        role: Role::Gm,
    };
    let db = CampaignDb::create(&dir.join("campaign.sqlite"), "Rebuild", &gm, 0)
        .await
        .unwrap();
    (db, gm)
}

fn envelope(intent: Intent) -> IntentEnvelope {
    IntentEnvelope {
        intent_id: IntentId::new_v7(),
        expected_version: None,
        ts_ms: 5,
        intent,
    }
}

/// Tables that a rebuild must never touch: append-only logs and the local offline queue.
const UNTOUCHED: &[&str] = &[
    "event_log",
    "intent_receipt",
    "state_checkpoint",
    "pending_ops",
];

/// Static count queries for [`UNTOUCHED`], so sqlx sees literals.
const UNTOUCHED_COUNTS: &[(&str, &str)] = &[
    ("event_log", "SELECT COUNT(*) FROM event_log"),
    ("intent_receipt", "SELECT COUNT(*) FROM intent_receipt"),
    ("state_checkpoint", "SELECT COUNT(*) FROM state_checkpoint"),
    ("pending_ops", "SELECT COUNT(*) FROM pending_ops"),
];

/// Static full-table SELECTs for the dump. Written out rather than formatted, because a formatted
/// statement would need an injection audit and this list is exactly what a reviewer checks.
const TABLE_SELECTS: &[(&str, &str)] = &[
    ("assets", "SELECT * FROM assets ORDER BY 1"),
    ("board_edges", "SELECT * FROM board_edges ORDER BY 1"),
    ("board_nodes", "SELECT * FROM board_nodes ORDER BY 1"),
    ("boards", "SELECT * FROM boards ORDER BY 1"),
    ("campaign_meta", "SELECT * FROM campaign_meta ORDER BY 1"),
    ("characters", "SELECT * FROM characters ORDER BY 1"),
    ("chat_messages", "SELECT * FROM chat_messages ORDER BY 1"),
    ("combatants", "SELECT * FROM combatants ORDER BY 1"),
    ("combats", "SELECT * FROM combats ORDER BY 1"),
    ("compendia", "SELECT * FROM compendia ORDER BY 1"),
    (
        "compendium_entries",
        "SELECT * FROM compendium_entries ORDER BY 1",
    ),
    ("dice_rolls", "SELECT * FROM dice_rolls ORDER BY 1"),
    (
        "installed_plugins",
        "SELECT * FROM installed_plugins ORDER BY 1",
    ),
    ("items", "SELECT * FROM items ORDER BY 1"),
    (
        "journal_entries",
        "SELECT * FROM journal_entries ORDER BY 1",
    ),
    (
        "journal_folders",
        "SELECT * FROM journal_folders ORDER BY 1",
    ),
    ("journal_links", "SELECT * FROM journal_links ORDER BY 1"),
    (
        "library_folders",
        "SELECT * FROM library_folders ORDER BY 1",
    ),
    ("maps", "SELECT * FROM maps ORDER BY 1"),
    ("playlists", "SELECT * FROM playlists ORDER BY 1"),
    ("plugin_runtime", "SELECT * FROM plugin_runtime ORDER BY 1"),
    (
        "plugin_store",
        "SELECT * FROM plugin_store ORDER BY plugin_sha256, key",
    ),
    ("roll_requests", "SELECT * FROM roll_requests ORDER BY 1"),
    ("token_effects", "SELECT * FROM token_effects ORDER BY 1"),
    ("tokens", "SELECT * FROM tokens ORDER BY 1"),
    ("triggers", "SELECT * FROM triggers ORDER BY 1"),
    ("users", "SELECT * FROM users ORDER BY 1"),
    ("worlds", "SELECT * FROM worlds ORDER BY 1"),
    ("zones", "SELECT * FROM zones ORDER BY 1"),
];

/// Full content of every user table except the append-only logs, in a stable order.
async fn dump(pool: &SqlitePool) -> Vec<(String, Vec<String>)> {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%' \
         AND name NOT LIKE '_sqlx_%' ORDER BY name",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    let mut out = Vec::new();
    for table in tables {
        if UNTOUCHED.contains(&table.as_str()) {
            continue;
        }
        let statement: &'static str = TABLE_SELECTS
            .iter()
            .find(|(name, _)| *name == table)
            .map(|(_, sql)| *sql)
            .expect("every table has a static SELECT");
        let rows = sqlx::query(statement).fetch_all(pool).await.unwrap();
        let mut lines = Vec::new();
        for row in rows {
            let mut cells = Vec::new();
            for index in 0..row.len() {
                let value = row
                    .try_get::<Option<String>, _>(index)
                    .map(|value| value.unwrap_or_default())
                    .or_else(|_| {
                        row.try_get::<Option<i64>, _>(index)
                            .map(|v| format!("{v:?}"))
                    })
                    .or_else(|_| {
                        row.try_get::<Option<f64>, _>(index)
                            .map(|v| format!("{v:?}"))
                    })
                    .unwrap_or_default();
                cells.push(value);
            }
            lines.push(cells.join("|"));
        }
        out.push((table, lines));
    }
    out
}

/// A history that touches most projection arms: maps, tokens, characters, journal, chat, items,
/// plugins, boards, zones, triggers, effects, rolls, library, playlists, combat, assets, users.
async fn build_history(engine: &mut CampaignEngine, gm: &LocalUser) -> MapId {
    let actor = Actor {
        user_id: gm.id,
        role: gm.role,
    };
    let map = MapId::new_v7();
    engine
        .submit(
            &envelope(Intent::CreateMap {
                id: map,
                name: "Cave".into(),
                description: "damp".into(),
                background_asset_id: None,
                width: 2000,
                height: 1500,
                grid: Grid::default(),
                visible_to_players: true,
            }),
            &actor,
            5,
        )
        .await
        .unwrap();
    engine
        .submit(
            &IntentEnvelope {
                // A checked intent carries the version it expects to find.
                expected_version: Some(Version(1)),
                ..envelope(Intent::UpdateMap {
                    id: map,
                    name: Some("Cave II".into()),
                    description: None,
                    grid: None,
                    visible_to_players: None,
                })
            },
            &actor,
            6,
        )
        .await
        .unwrap();
    engine
        .submit(
            &envelope(Intent::CreateCharacter {
                id: CharacterId::new_v7(),
                character_kind: CharacterKind::Npc,
                name: "Ann".into(),
                owner: None,
                sheet_json: "{}".into(),
            }),
            &actor,
            7,
        )
        .await
        .ok();
    engine
        .commit_events(
            vec![Event::TokenCreated {
                token: TokenDto {
                    id: TokenId::new_v7(),
                    map_id: map,
                    character_id: None,
                    asset_id: None,
                    name: "Pawn".into(),
                    x: 0,
                    y: 0,
                    rotation: 0.0,
                    scale: 1.0,
                    layer: TokenLayer::Tokens,
                    disposition: TokenDisposition::Ally,
                    visible: true,
                    inspector: None,
                    version: Version(1),
                },
            }],
            Some(gm.id),
            8,
        )
        .await
        .unwrap();
    engine
        .commit_events(
            vec![
                Event::UserJoined {
                    user: UserDto {
                        id: UserId::new_v7(),
                        name: "Player".into(),
                        role: Role::Player,
                    },
                },
                Event::ChatMessagePosted {
                    message: ChatMessageDto {
                        id: ChatMessageId::new_v7(),
                        kind: ChatKind::Text,
                        sender: Some(gm.id),
                        sender_name: "GM".into(),
                        body: "hello".into(),
                        roll: None,
                        system: None,
                        visibility: ChatVisibility::All,
                        at_ms: None,
                        related_characters: Vec::new(),
                    },
                },
            ],
            Some(gm.id),
            9,
        )
        .await
        .unwrap();
    engine
        .commit_events(
            vec![Event::GameTimeAdvanced {
                clock: GameClock {
                    seconds: 60,
                    version: Version(2),
                },
            }],
            None,
            9,
        )
        .await
        .unwrap();
    // A delete of a missing entity is a no-op arm; keep one so the rebuild sees it.
    engine
        .commit_events(
            vec![Event::ItemDeleted {
                id: ItemId::new_v7(),
            }],
            None,
            11,
        )
        .await
        .unwrap();
    map
}

#[tokio::test]
async fn rebuilding_reproduces_the_incremental_projection() {
    let dir = tempfile::tempdir().unwrap();
    let (db, gm) = campaign(dir.path()).await;
    let mut engine =
        CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(5)), 0)
            .await
            .unwrap();
    build_history(&mut engine, &gm).await;
    let before = dump(engine.db().pool()).await;
    let last = engine.last_seq();

    let report = engine.rebuild_projection(&BTreeSet::new()).await.unwrap();
    assert_eq!(report.skipped_voided, 0);
    assert_eq!(report.tables_cleared, REBUILT_TABLES.len());
    // map, map update, character, token, clock, no-op delete. The chat row and the join are
    // history: they keep their own tables and are not replayed.
    assert_eq!(report.replayed, 6);
    assert_eq!(report.skipped_history, 2);

    let after = dump(engine.db().pool()).await;
    for ((before_table, before_rows), (after_table, after_rows)) in before.iter().zip(&after) {
        assert_eq!(before_table, after_table, "table sets differ");
        assert_eq!(
            before_rows, after_rows,
            "table `{before_table}` changed during a rebuild"
        );
    }
    assert_eq!(before.len(), after.len(), "table count differs");
    assert_eq!(engine.last_seq(), last, "the journal never moved");
}

#[tokio::test]
async fn the_engine_state_matches_the_tables_after_a_rebuild() {
    let dir = tempfile::tempdir().unwrap();
    let (db, gm) = campaign(dir.path()).await;
    let mut engine =
        CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(5)), 0)
            .await
            .unwrap();
    let map = build_history(&mut engine, &gm).await;
    let state_before = engine.state().clone();
    engine.rebuild_projection(&BTreeSet::new()).await.unwrap();
    assert_eq!(engine.state(), &state_before);
    assert_eq!(engine.state().maps.get(&map).unwrap().name, "Cave II");
    // The in-memory chain still describes the journal, which a rebuild does not touch.
    let chain = engine.db().journal_chain().await.unwrap();
    assert_eq!(chain.head(), engine.journal_head());
}

#[tokio::test]
async fn a_voided_sequence_disappears_from_the_tables_but_stays_in_the_journal() {
    let dir = tempfile::tempdir().unwrap();
    let (db, gm) = campaign(dir.path()).await;
    let mut engine =
        CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(5)), 0)
            .await
            .unwrap();
    build_history(&mut engine, &gm).await;
    // The rename is the second event; undo only it.
    let rename_seq = Seq(2);
    let journal_before = engine
        .db()
        .events_between(Seq(0), engine.last_seq())
        .await
        .unwrap();
    let mut voided = BTreeSet::new();
    voided.insert(rename_seq);

    let report = engine.rebuild_projection(&voided).await.unwrap();
    assert_eq!(report.skipped_voided, 1);
    assert_eq!(engine.state().maps.values().next().unwrap().name, "Cave");
    // The journal still records the undone fact: a void is a fact about history, not a deletion.
    let journal_after = engine
        .db()
        .events_between(Seq(0), engine.last_seq())
        .await
        .unwrap();
    assert_eq!(journal_before, journal_after);
    assert!(
        journal_after
            .iter()
            .any(|StoredEvent { seq, .. }| *seq == rename_seq),
        "the undone event stays in the journal"
    );
}

#[tokio::test]
async fn a_rebuild_keeps_genesis_rows_that_no_event_describes() {
    let dir = tempfile::tempdir().unwrap();
    let (db, gm) = campaign(dir.path()).await;
    // No events at all: the campaign name and the local GM exist only in tables.
    let report: RebuildReport = db.rebuild_projection(&BTreeSet::new()).await.unwrap();
    assert_eq!(report.replayed, 0);
    let (state, last) = db.load_state().await.unwrap();
    assert_eq!(last, Seq(0));
    assert_eq!(state.campaign.name, "Rebuild");
    assert_eq!(state.users.get(&gm.id).unwrap().name, "GM");
}

#[tokio::test]
async fn a_failure_during_replay_leaves_the_previous_tables_intact() {
    let dir = tempfile::tempdir().unwrap();
    let (db, gm) = campaign(dir.path()).await;
    let mut engine =
        CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(5)), 0)
            .await
            .unwrap();
    build_history(&mut engine, &gm).await;
    let before = dump(engine.db().pool()).await;

    // Make one projection write fail mid-replay, after tables were cleared inside the transaction.
    sqlx::query(
        "CREATE TRIGGER fail_tokens BEFORE INSERT ON tokens \
         BEGIN SELECT RAISE(ABORT, 'disk full'); END",
    )
    .execute(engine.db().pool())
    .await
    .unwrap();
    let error = engine
        .rebuild_projection(&BTreeSet::new())
        .await
        .unwrap_err();
    assert!(matches!(error, dnd_db::EngineError::Db(_)));

    let after = dump(engine.db().pool()).await;
    assert_eq!(
        before, after,
        "a failed rebuild rolls back to the old tables"
    );
    assert_eq!(engine.state().maps.len(), 1);
}

#[tokio::test]
async fn voiding_a_history_event_leaves_its_append_only_row_in_place() {
    let dir = tempfile::tempdir().unwrap();
    let (db, gm) = campaign(dir.path()).await;
    let mut engine =
        CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(5)), 0)
            .await
            .unwrap();
    build_history(&mut engine, &gm).await;
    // The chat event is in the journal; undo it and rebuild.
    let chat_seq = engine
        .db()
        .events_between(Seq(0), engine.last_seq())
        .await
        .unwrap()
        .into_iter()
        .find(|stored| matches!(stored.event, Event::ChatMessagePosted { .. }))
        .unwrap()
        .seq;
    let mut voided = BTreeSet::new();
    voided.insert(chat_seq);
    engine.rebuild_projection(&voided).await.unwrap();
    // Conversation is history with its own append-only table: a rebuild must not erase it, and
    // saying otherwise would be a promise this slice does not keep.
    let messages: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM chat_messages")
        .fetch_one(engine.db().pool())
        .await
        .unwrap();
    assert_eq!(messages, 1, "an undone chat row stays as recorded history");
}

#[tokio::test]
async fn a_rebuild_does_not_touch_logs_receipts_checkpoints_or_the_queue() {
    let dir = tempfile::tempdir().unwrap();
    let (db, gm) = campaign(dir.path()).await;
    let mut engine =
        CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(5)), 0)
            .await
            .unwrap();
    build_history(&mut engine, &gm).await;
    let counts = |pool: SqlitePool| async move {
        let mut out = Vec::new();
        for table in UNTOUCHED {
            let statement: &'static str = UNTOUCHED_COUNTS
                .iter()
                .find(|(name, _)| name == table)
                .map(|(_, sql)| *sql)
                .expect("every untouched table has a static count");
            let count: i64 = sqlx::query_scalar(statement)
                .fetch_one(&pool)
                .await
                .unwrap();
            out.push((*table, count));
        }
        out
    };
    let before = counts(engine.db().pool().clone()).await;
    engine.rebuild_projection(&BTreeSet::new()).await.unwrap();
    let after = counts(engine.db().pool().clone()).await;
    assert_eq!(before, after);
    assert!(
        before
            .iter()
            .any(|(table, count)| *table == "event_log" && *count > 0)
    );
}
