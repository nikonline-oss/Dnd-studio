//! EV-2.3: journal checkpoints — replay base, canonical hash and rolling chain.
//!
//! The property under test is the one ADR-0071 states: a checkpoint plus the delta after it must
//! describe the same state as the live projection, and a checkpoint that does not belong to the
//! journal must be dropped with a diagnostic instead of being trusted.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use dnd_db::{
    CampaignDb, CampaignEngine, CheckpointPolicy, DEFAULT_CHECKPOINT_RETENTION, LocalUser,
    verify_checkpoint,
};
use dnd_game_core::{
    Actor, IntentWindow, JournalChain, STATE_FORMAT_VERSION, SplitMix64, StateCheckpoint,
    replay_from, state_hash,
};
use dnd_protocol::*;

async fn campaign(dir: &std::path::Path) -> (CampaignDb, LocalUser) {
    let gm = LocalUser {
        id: UserId::new_v7(),
        name: "GM".into(),
        role: Role::Gm,
    };
    let db = CampaignDb::create(&dir.join("campaign.sqlite"), "Journal", &gm, 0)
        .await
        .unwrap();
    (db, gm)
}

fn create_map() -> IntentEnvelope {
    IntentEnvelope {
        intent_id: IntentId::new_v7(),
        expected_version: None,
        ts_ms: 0,
        intent: Intent::CreateMap {
            id: MapId::new_v7(),
            name: "Cave".into(),
            description: String::new(),
            background_asset_id: None,
            width: 4000,
            height: 3000,
            grid: Grid::default(),
            visible_to_players: true,
        },
    }
}

#[tokio::test]
async fn a_new_campaign_starts_with_a_genesis_checkpoint_that_matches_its_state() {
    let dir = tempfile::tempdir().unwrap();
    let (db, gm) = campaign(dir.path()).await;
    let checkpoint = db.latest_state_checkpoint().await.unwrap().unwrap();
    assert_eq!(checkpoint.journal_seq, Seq(0));
    assert_eq!(checkpoint.state_format, STATE_FORMAT_VERSION);
    assert_eq!(checkpoint.prefix_hash, JournalChain::genesis().head());
    // The campaign name and its local GM are written straight to tables, with no event, so the
    // baseline is the only durable description of the state at seq 0.
    let (loaded, last) = db.load_state().await.unwrap();
    assert_eq!(last, Seq(0));
    assert_eq!(state_hash(&checkpoint.state), state_hash(&loaded));
    assert_eq!(checkpoint.state.campaign.name, "Journal");
    assert_eq!(checkpoint.state.users.get(&gm.id).unwrap().name, "GM");
}

#[tokio::test]
async fn replay_from_the_checkpoint_matches_the_live_projection() {
    let dir = tempfile::tempdir().unwrap();
    let (db, gm) = campaign(dir.path()).await;
    let mut engine =
        CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(3)), 0)
            .await
            .unwrap();
    let actor = Actor {
        user_id: gm.id,
        role: gm.role,
    };
    for _ in 0..3 {
        engine.submit(&create_map(), &actor, 0).await.unwrap();
    }
    let baseline = engine
        .db()
        .latest_state_checkpoint()
        .await
        .unwrap()
        .unwrap();
    let last = engine.last_seq();
    let stored = engine
        .db()
        .events_between(baseline.journal_seq, last)
        .await
        .unwrap();
    let replayed = replay_from(&baseline.state, stored.into_iter().map(|event| event.event));
    assert_eq!(state_hash(&replayed), state_hash(engine.state()));
}

#[tokio::test]
async fn the_cadence_writes_a_checkpoint_after_the_committed_batch() {
    let dir = tempfile::tempdir().unwrap();
    let (db, gm) = campaign(dir.path()).await;
    let mut engine =
        CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(3)), 0)
            .await
            .unwrap()
            .with_checkpoint_policy(CheckpointPolicy::every(2, DEFAULT_CHECKPOINT_RETENTION));
    let actor = Actor {
        user_id: gm.id,
        role: gm.role,
    };
    for _ in 0..3 {
        engine.submit(&create_map(), &actor, 7).await.unwrap();
    }
    let latest = engine
        .db()
        .latest_state_checkpoint()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        latest.journal_seq,
        Seq(2),
        "a checkpoint at the second event"
    );
    assert_eq!(latest.state.maps.len(), 2);
    // The checkpoint describes the journal at its own sequence, not the whole journal.
    let chain = engine.db().journal_chain_at(Seq(2)).await.unwrap();
    verify_checkpoint(&latest, &chain).unwrap();
    assert_ne!(
        chain.head(),
        engine.db().journal_chain().await.unwrap().head(),
        "the journal has moved past the checkpoint"
    );
    // The next event has no checkpoint of its own: cadence, not every batch.
    assert_eq!(engine.last_seq(), Seq(3));
}

#[tokio::test]
async fn a_checkpoint_that_does_not_belong_to_the_journal_is_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let (db, gm) = campaign(dir.path()).await;
    let mut engine =
        CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(3)), 0)
            .await
            .unwrap();
    let actor = Actor {
        user_id: gm.id,
        role: gm.role,
    };
    engine.submit(&create_map(), &actor, 0).await.unwrap();
    // A checkpoint whose recorded prefix describes another journal.
    let mut foreign = JournalChain::genesis();
    foreign.extend(b"an event that never happened");
    let tampered = StateCheckpoint::capture(engine.state(), Seq(1), foreign);
    engine
        .db()
        .save_state_checkpoint(&tampered, 0, DEFAULT_CHECKPOINT_RETENTION)
        .await
        .unwrap();
    assert!(
        engine.verified_checkpoint().await.unwrap().is_none(),
        "a foreign prefix is refused, not trusted"
    );
    // The projection is still the load path and is unaffected.
    assert_eq!(engine.db().load_state().await.unwrap().1, Seq(1));
}

#[tokio::test]
async fn safe_mode_never_writes_a_checkpoint() {
    let dir = tempfile::tempdir().unwrap();
    let (db, gm) = campaign(dir.path()).await;
    let mut engine =
        CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(3)), 0)
            .await
            .unwrap()
            .with_checkpoint_policy(CheckpointPolicy::every(1, DEFAULT_CHECKPOINT_RETENTION));
    engine.enter_safe_mode();
    let actor = Actor {
        user_id: gm.id,
        role: gm.role,
    };
    engine.submit(&create_map(), &actor, 0).await.unwrap();
    let latest = engine
        .db()
        .latest_state_checkpoint()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        latest.journal_seq,
        Seq(0),
        "the only checkpoint is still the genesis one"
    );
}

#[tokio::test]
async fn playback_is_not_stored_in_the_canonical_state() {
    let dir = tempfile::tempdir().unwrap();
    let (db, gm) = campaign(dir.path()).await;
    let mut engine =
        CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(3)), 0)
            .await
            .unwrap();
    let actor = Actor {
        user_id: gm.id,
        role: gm.role,
    };
    engine.submit(&create_map(), &actor, 0).await.unwrap();
    let before = state_hash(engine.state());
    let mut sounding = engine.state().clone();
    sounding.sounds.insert(
        AssetId::new_v7(),
        SoundDto {
            asset_id: AssetId::new_v7(),
            sha256: "b".repeat(64),
            mime: "audio/ogg".to_owned(),
            volume: 50,
            looped: true,
            position_ms: 0,
            paused: false,
            sting: false,
        },
    );
    assert_eq!(state_hash(&sounding), before);
}

#[tokio::test]
async fn retention_keeps_the_newest_bases_and_never_rewrites() {
    let dir = tempfile::tempdir().unwrap();
    let (db, _gm) = campaign(dir.path()).await;
    let state = db.load_state().await.unwrap().0;
    for seq in 1..=5 {
        let checkpoint =
            StateCheckpoint::capture(&state, Seq(seq), db.journal_chain().await.unwrap());
        db.save_state_checkpoint(&checkpoint, 0, 2).await.unwrap();
    }
    let kept: Vec<i64> = sqlx::query_scalar("SELECT seq FROM state_checkpoint ORDER BY seq")
        .fetch_all(db.pool())
        .await
        .unwrap();
    assert_eq!(kept, [4, 5], "two newest bases survive");
    let latest = db.latest_state_checkpoint().await.unwrap().unwrap();
    assert_eq!(latest.journal_seq, Seq(5));
    let at = db.state_checkpoint_at(Seq(4)).await.unwrap().unwrap();
    assert_eq!(at.journal_seq, Seq(4));
    assert!(db.state_checkpoint_at(Seq(1)).await.unwrap().is_none());
}

#[tokio::test]
async fn a_campaign_without_checkpoints_falls_back_to_the_projection() {
    let dir = tempfile::tempdir().unwrap();
    let (db, gm) = campaign(dir.path()).await;
    let mut engine =
        CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(3)), 0)
            .await
            .unwrap();
    let actor = Actor {
        user_id: gm.id,
        role: gm.role,
    };
    engine.submit(&create_map(), &actor, 0).await.unwrap();
    let folder = dir.path().to_owned();
    engine.close().await.unwrap();

    // A campaign whose bases were pruned away (or written before migration 0030) has none; the
    // projection still loads and replay is the only recovery path, which is the pre-0030 behaviour.
    let (db, _report) = CampaignDb::open(&folder.join("campaign.sqlite"), 0)
        .await
        .unwrap();
    sqlx::query("DELETE FROM state_checkpoint")
        .execute(db.pool())
        .await
        .unwrap();
    assert!(db.latest_state_checkpoint().await.unwrap().is_none());
    let (state, last) = db.load_state().await.unwrap();
    assert_eq!(last, Seq(1));
    assert_eq!(state.maps.len(), 1);
    assert_eq!(db.journal_chain().await.unwrap().head().to_hex().len(), 64);
}

#[tokio::test]
async fn a_checkpoint_cannot_be_rewritten() {
    let dir = tempfile::tempdir().unwrap();
    let (db, _gm) = campaign(dir.path()).await;
    sqlx::query("UPDATE state_checkpoint SET seq = 9 WHERE seq = 0")
        .execute(db.pool())
        .await
        .expect_err("a checkpoint is append-only");
}
