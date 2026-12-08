//! Private durable plugin entropy: a real SQLite file, two racing writers, corruption, a leaking
//! trigger and a projection rebuild.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code

use dnd_db::{CampaignDb, LocalUser};
use dnd_game_core::snapshot_for;
use dnd_protocol::{Role, UserId};
use std::collections::BTreeSet;
use std::path::PathBuf;

const KEY: &str = "plugin.dice.seed.v1";

fn gm() -> LocalUser {
    LocalUser {
        id: UserId::new_v7(),
        name: "GM".into(),
        role: Role::Gm,
    }
}

fn file(dir: &tempfile::TempDir) -> PathBuf {
    dir.path().join("c.sqlite")
}

async fn raw(db: &CampaignDb, value: &str) {
    sqlx::query("INSERT INTO campaign_meta (key, value) VALUES (?, ?) ON CONFLICT (key) DO UPDATE SET value = excluded.value")
        .bind(KEY)
        .bind(value)
        .execute(db.pool())
        .await
        .unwrap();
}

async fn stored(db: &CampaignDb) -> String {
    sqlx::query_scalar("SELECT value FROM campaign_meta WHERE key = ?")
        .bind(KEY)
        .fetch_one(db.pool())
        .await
        .unwrap()
}

#[tokio::test]
async fn the_seed_is_absent_until_initialized_then_stored_and_reopened() {
    let dir = tempfile::tempdir().unwrap();
    let path = file(&dir);
    let db = CampaignDb::create(&path, "Entropy", &gm(), 0)
        .await
        .unwrap();
    assert_eq!(db.plugin_entropy_seed().await.unwrap(), None);

    let seed = [0x5au8; 32];
    assert_eq!(db.init_plugin_entropy_seed(seed).await.unwrap(), seed);
    assert_eq!(db.plugin_entropy_seed().await.unwrap(), Some(seed));

    let value = stored(&db).await;
    assert_eq!(value, "5a".repeat(32));
    assert_eq!(value.len(), 64);
    assert!(
        value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    );

    // A different candidate never replaces the stored winner.
    assert_eq!(
        db.init_plugin_entropy_seed([0xa5u8; 32]).await.unwrap(),
        seed
    );

    db.close().await.unwrap();
    let (reopened, _report) = CampaignDb::open(&path, 0).await.unwrap();
    assert_eq!(reopened.plugin_entropy_seed().await.unwrap(), Some(seed));
    assert_eq!(
        reopened.init_plugin_entropy_seed([0u8; 32]).await.unwrap(),
        seed
    );
}

#[tokio::test]
async fn a_corrupt_seed_is_reported_without_leaking_and_never_rotated() {
    let dir = tempfile::tempdir().unwrap();
    let path = file(&dir);
    let db = CampaignDb::create(&path, "Entropy", &gm(), 0)
        .await
        .unwrap();

    for bad in [
        "0".repeat(62),
        format!("{}zz", "0".repeat(62)),
        "AB".repeat(32),
    ] {
        raw(&db, &bad).await;
        let err = db.plugin_entropy_seed().await.unwrap_err();
        let shown = format!("{err} {err:?}");
        assert!(
            !shown.contains(bad.as_str()),
            "the stored secret must not appear in the error"
        );
        assert!(shown.contains("campaign_meta.value"));
        assert!(db.init_plugin_entropy_seed([0x44u8; 32]).await.is_err());
        assert_eq!(
            stored(&db).await,
            bad,
            "corrupt seeds are never overwritten"
        );
        sqlx::query("DELETE FROM campaign_meta WHERE key = ?")
            .bind(KEY)
            .execute(db.pool())
            .await
            .unwrap();
    }
    assert_eq!(db.plugin_entropy_seed().await.unwrap(), None);
}

#[tokio::test]
async fn a_failing_insert_reports_storage_unavailable_and_leaves_no_row() {
    let dir = tempfile::tempdir().unwrap();
    let path = file(&dir);
    let db = CampaignDb::create(&path, "Entropy", &gm(), 0)
        .await
        .unwrap();

    let candidate = [0xa7u8; 32];
    let candidate_hex = "a7".repeat(32);
    // A fixed literal, so the trigger text itself is auditable at a glance: the key and the
    // seed hex are the same constants the test asserts about.
    sqlx::query(
        "CREATE TRIGGER plugin_seed_leak_probe BEFORE INSERT ON campaign_meta \
         WHEN NEW.key = 'plugin.dice.seed.v1' \
         BEGIN SELECT RAISE(FAIL, 'a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7'); END",
    )
    .execute(db.pool())
    .await
    .unwrap();

    let err = db.init_plugin_entropy_seed(candidate).await.unwrap_err();
    let shown = format!("{err} {err:?}");
    assert!(
        !shown.contains(&candidate_hex),
        "the trigger message must not reach the error"
    );
    assert!(
        shown.contains("plugin entropy storage unavailable"),
        "driver failures are classified as storage unavailable, not corrupt seed"
    );

    let absent: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM campaign_meta WHERE key = ?")
        .bind(KEY)
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(absent, 0, "a failed insert leaves no seed row");
    assert_eq!(db.plugin_entropy_seed().await.unwrap(), None);
}

#[tokio::test]
async fn concurrent_initializers_agree_on_a_single_winner() {
    let dir = tempfile::tempdir().unwrap();
    let path = file(&dir);
    CampaignDb::create(&path, "Entropy", &gm(), 0)
        .await
        .unwrap()
        .close()
        .await
        .unwrap();
    let (first, _first_report) = CampaignDb::open(&path, 0).await.unwrap();
    let (second, _second_report) = CampaignDb::open(&path, 0).await.unwrap();

    let (left, right) = tokio::join!(
        first.init_plugin_entropy_seed([0x11u8; 32]),
        second.init_plugin_entropy_seed([0x22u8; 32]),
    );
    let left = left.unwrap();
    let right = right.unwrap();
    assert_eq!(left, right, "the INSERT serializes the race");
    assert!(left == [0x11u8; 32] || left == [0x22u8; 32]);
    assert_eq!(first.plugin_entropy_seed().await.unwrap(), Some(left));
    assert_eq!(second.plugin_entropy_seed().await.unwrap(), Some(left));
}

#[tokio::test]
async fn rebuilding_the_projection_keeps_the_seed_out_of_state_snapshots_checkpoints_and_event_log()
{
    let dir = tempfile::tempdir().unwrap();
    let path = file(&dir);
    let db = CampaignDb::create(&path, "Entropy", &gm(), 0)
        .await
        .unwrap();
    let seed = [0x7eu8; 32];
    assert_eq!(db.init_plugin_entropy_seed(seed).await.unwrap(), seed);

    let (baseline, seq) = db.load_state().await.unwrap();
    let before = serde_json::to_string(&baseline).unwrap();

    db.rebuild_projection(&BTreeSet::new()).await.unwrap();

    let (rebuilt, _seq) = db.load_state().await.unwrap();
    let after = serde_json::to_string(&rebuilt).unwrap();
    assert_eq!(after, before, "rebuild preserves existing state fields");

    for serialized in [&before, &after] {
        assert!(
            !serialized.contains(KEY),
            "the serialized state never carries the seed key"
        );
        assert!(
            !serialized.contains(&"7e".repeat(32)),
            "the serialized state never carries the seed value"
        );
    }

    for role in [Role::Gm, Role::CoGm, Role::Player, Role::Spectator] {
        let snapshot_for_role = snapshot_for(role, &baseline, seq, []);
        let serialized = serde_json::to_string(&snapshot_for_role).unwrap();
        assert!(
            !serialized.contains(KEY),
            "the {role:?} snapshot never carries the seed key"
        );
        assert!(
            !serialized.contains(&"7e".repeat(32)),
            "the {role:?} snapshot never carries the seed value"
        );
    }

    let stored_checkpoint = db.latest_state_checkpoint().await.unwrap().unwrap();
    let serialized = serde_json::to_string(&stored_checkpoint.state).unwrap();
    assert!(
        !serialized.contains(KEY),
        "the checkpoint never carries the seed key"
    );
    assert!(
        !serialized.contains(&"7e".repeat(32)),
        "the checkpoint never carries the seed value"
    );

    let events: Vec<String> = sqlx::query_scalar("SELECT event FROM event_log")
        .fetch_all(db.pool())
        .await
        .unwrap();
    for event in events {
        assert!(!event.contains(KEY), "no event carries the seed key");
        assert!(
            !event.contains(&"7e".repeat(32)),
            "no event carries the seed value"
        );
    }

    assert_eq!(
        db.plugin_entropy_seed().await.unwrap(),
        Some(seed),
        "rebuilding the projection must not drop the durable seed"
    );
}
