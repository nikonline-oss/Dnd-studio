//! Stable dice entropy across real guest runs, commits and restarts.
//!
//! These tests use the real helper process and a real SQLite file. Failures here mean the
//! campaign seed was not read before the OS, was rotated, or the identity leaked unstable state.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::sync::Arc;

use dnd_db::{CampaignDb, CampaignEngine};
use dnd_game_core::{IntentWindow, SplitMix64};
use dnd_plugin_adapter::EffectLimits;
use dnd_plugin_host::{AllowedSource, GuestOutcome, HelperLocation, Host};
use dnd_plugin_runner::{RunError, Runner};
use dnd_protocol::{
    Event, EventBatch, Intent, IntentId, IntentOutcome, RejectReason, plugin_store::PluginDiceDraw,
};

use support::*;

fn guest_parts(error: RunError) -> (GuestOutcome, String) {
    match error {
        RunError::Guest { outcome, detail } => (outcome, detail),
        other => panic!("expected guest failure, got {other}"),
    }
}

fn runner_labelled(campaign: &str) -> Runner {
    Runner::new(host(), campaign, EffectLimits::new(64, 64 * 1024).unwrap())
}

fn draws(batch: &EventBatch) -> Vec<PluginDiceDraw> {
    let mut out = Vec::new();
    for event in &batch.events {
        if let Event::PluginDiceRolled { draws, .. } = event {
            out.extend(draws.iter().cloned());
        }
    }
    out
}

const SEED_KEY: &str = "plugin.dice.seed.v1";

fn missing_runner(campaign: &str) -> Runner {
    let dir = tempfile::tempdir().unwrap();
    let helper = dir.path().join("helper-does-not-exist");
    Runner::new(
        Arc::new(
            Host::new(
                dnd_plugin_host::HostPolicy::v0(),
                HelperLocation::Explicit(helper),
            )
            .unwrap(),
        ),
        campaign,
        EffectLimits::new(64, 64 * 1024).unwrap(),
    )
}

async fn raw_seed(db: &CampaignDb, value: &str) {
    sqlx::query("INSERT INTO campaign_meta (key, value) VALUES (?, ?) ON CONFLICT (key) DO UPDATE SET value = excluded.value")
        .bind(SEED_KEY)
        .bind(value)
        .execute(db.pool())
        .await
        .unwrap();
}

async fn stored_seed(db: &CampaignDb) -> String {
    sqlx::query_scalar("SELECT value FROM campaign_meta WHERE key = ?")
        .bind(SEED_KEY)
        .fetch_one(db.pool())
        .await
        .unwrap()
}

async fn audit_count(db: &CampaignDb) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM event_log WHERE event LIKE '%plugin_dice_rolled%'")
        .fetch_one(db.pool())
        .await
        .unwrap()
}

#[tokio::test]
async fn a_guest_that_rolls_then_throws_fails_identically_on_repeat() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = engine(dir.path()).await;
    let body = "const r = ctx.dice.roll('1d6'); throw new Error('after ' + r.total)";
    let archive = source(body).sha256().to_owned();
    install(&mut engine, &gm, "runner", &archive).await;
    let envelope = invocation("runner", &archive);
    let shared = runner();

    let first = shared
        .invoke(&mut engine, &envelope, &gm, 10, &source(body))
        .await
        .unwrap_err();
    let second = shared
        .invoke(&mut engine, &envelope, &gm, 11, &source(body))
        .await
        .unwrap_err();

    let (outcome, detail) = guest_parts(first);
    assert_eq!(outcome, GuestOutcome::GuestException);
    assert_eq!((outcome, detail), guest_parts(second));
    assert_eq!(audit_count(engine.db()).await, 0);
}

#[tokio::test]
async fn changing_only_source_generation_keeps_the_same_roll_after_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("campaign.sqlite");
    let (mut engine, gm) = engine(dir.path()).await;
    let body = "const r = ctx.dice.roll('2d6'); throw new Error('seen ' + r.total)";
    let archive = source(body).sha256().to_owned();
    install(&mut engine, &gm, "runner", &archive).await;
    let envelope = invocation("runner", &archive);

    let first = runner()
        .invoke(&mut engine, &envelope, &gm, 10, &source(body))
        .await
        .unwrap_err();
    let detail = guest_parts(first).1;
    engine.close().await.unwrap();

    let db = CampaignDb::open(&path, 30).await.unwrap().0;
    let mut reopened =
        CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(3)), 30)
            .await
            .unwrap();
    // Same body (same sha256), different source generation: generation is not identity.
    let changed = AllowedSource::internal_fixture("runner-fixture", body, 2);
    let second = runner()
        .invoke(&mut reopened, &envelope, &gm, 40, &changed)
        .await
        .unwrap_err();
    assert_eq!(
        detail,
        guest_parts(second).1,
        "generation must not change dice entropy"
    );
}

#[tokio::test]
async fn a_failed_commit_keeps_the_seed_and_replays_the_same_roll() {
    let dir = tempfile::tempdir().unwrap();
    let fault_path = dir.path().join("campaign.sqlite");
    let (mut engine, gm) = engine(dir.path()).await;
    let body = "ctx.store.set('pending', 7); const r = ctx.dice.roll('3d6'); ctx.journal.record('seen', {total: r.total}); 'ok'";
    let archive = source(body).sha256().to_owned();
    install(&mut engine, &gm, "runner", &archive).await;
    let envelope = invocation("runner", &archive);

    sqlx::query("CREATE TRIGGER fail_dice_audit BEFORE INSERT ON event_log WHEN NEW.event LIKE '%plugin_dice_rolled%' BEGIN SELECT RAISE(FAIL, 'dice audit blocked'); END")
        .execute(engine.db().pool())
        .await
        .unwrap();

    let previous_state = engine.state().clone();
    let previous_seq = engine.last_seq();
    let previous_chain = engine.db().journal_chain().await.unwrap();
    let previous_events: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM event_log")
        .fetch_one(engine.db().pool())
        .await
        .unwrap();

    let failed = runner()
        .invoke(&mut engine, &envelope, &gm, 10, &source(body))
        .await;
    assert!(
        matches!(failed, Err(RunError::Engine(_))),
        "the audit insert must fail as a storage error"
    );
    assert_eq!(engine.state(), &previous_state, "state is unchanged");
    assert_eq!(engine.last_seq(), previous_seq, "no fact was committed");
    assert_eq!(
        engine.db().journal_chain().await.unwrap(),
        previous_chain,
        "the journal is unchanged"
    );
    let events_after: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM event_log")
        .fetch_one(engine.db().pool())
        .await
        .unwrap();
    assert_eq!(events_after, previous_events, "no event row was written");
    assert!(store_rows(&engine, &archive).is_empty());
    assert_eq!(audit_count(engine.db()).await, 0);
    assert_eq!(
        engine.recall_intent(&envelope, 11).await.unwrap(),
        None,
        "a failed commit leaves no accepted receipt"
    );
    assert!(
        engine.db().plugin_entropy_seed().await.unwrap().is_some(),
        "the private seed is initialized before the guest and survives the rollback"
    );
    engine.close().await.unwrap();

    let control_dir = tempfile::tempdir().unwrap();
    let control_path = control_dir.path().join("campaign.sqlite");
    std::fs::copy(&fault_path, &control_path).unwrap();

    let fault_db = CampaignDb::open(&fault_path, 40).await.unwrap().0;
    sqlx::query("DROP TRIGGER fail_dice_audit")
        .execute(fault_db.pool())
        .await
        .unwrap();
    let mut fault_engine = CampaignEngine::load(
        fault_db,
        IntentWindow::DEFAULT,
        Box::new(SplitMix64::new(7)),
        40,
    )
    .await
    .unwrap();
    let fault = runner_labelled("fault")
        .invoke(&mut fault_engine, &envelope, &gm, 50, &source(body))
        .await
        .unwrap();
    let fault_batch = fault.batch.expect("the retried run commits");

    let control_db = CampaignDb::open(&control_path, 60).await.unwrap().0;
    sqlx::query("DROP TRIGGER fail_dice_audit")
        .execute(control_db.pool())
        .await
        .unwrap();
    let mut control_engine = CampaignEngine::load(
        control_db,
        IntentWindow::DEFAULT,
        Box::new(SplitMix64::new(9)),
        60,
    )
    .await
    .unwrap();
    let control = runner_labelled("control")
        .invoke(&mut control_engine, &envelope, &gm, 70, &source(body))
        .await
        .unwrap();
    let control_batch = control.batch.expect("the control run commits");

    assert_eq!(
        draws(&fault_batch),
        draws(&control_batch),
        "the persisted seed reproduces the roll across a failed commit and restart"
    );
    assert_eq!(audit_count(fault_engine.db()).await, 1);
    assert_eq!(audit_count(control_engine.db()).await, 1);
}

#[tokio::test]
async fn an_accepted_retry_is_recalled_before_a_missing_helper_or_corrupt_seed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("campaign.sqlite");
    let (mut engine, gm) = engine(dir.path()).await;
    let body = "const r = ctx.dice.roll('1d6'); 'accepted ' + r.total";
    let archive = source(body).sha256().to_owned();
    install(&mut engine, &gm, "runner", &archive).await;
    let envelope = invocation("runner", &archive);

    let first = runner()
        .invoke(&mut engine, &envelope, &gm, 10, &source(body))
        .await
        .unwrap();
    let first_batch = first.batch.expect("the first run commits");
    assert!(!draws(&first_batch).is_empty(), "the first run rolled dice");
    let accepted = first.outcome;
    engine.close().await.unwrap();

    let db = CampaignDb::open(&path, 20).await.unwrap().0;
    raw_seed(&db, "corrupt").await;
    let mut reopened =
        CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(11)), 20)
            .await
            .unwrap();

    let retry = missing_runner("retry")
        .invoke(&mut reopened, &envelope, &gm, 30, &source(body))
        .await
        .unwrap();
    assert_eq!(retry.outcome, accepted);
    assert!(retry.batch.is_none(), "a receipt returns no batch");

    let mut changed = envelope.clone();
    let Intent::InvokePluginEntrypoint { input, .. } = &mut changed.intent else {
        panic!("expected invocation envelope");
    };
    *input = "different input".to_owned();
    let rejected = missing_runner("changed")
        .invoke(&mut reopened, &changed, &gm, 40, &source(body))
        .await
        .unwrap();
    assert_eq!(
        rejected.outcome,
        IntentOutcome::Rejected {
            reason: RejectReason::IntentIdReused
        }
    );
    assert!(
        rejected.batch.is_none(),
        "reuse is refused before any guest"
    );
}

#[tokio::test]
async fn a_corrupt_seed_fails_storage_before_the_missing_helper_and_is_not_rotated() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = engine(dir.path()).await;
    let body = "const r = ctx.dice.roll('1d6'); 'never'";
    let archive = source(body).sha256().to_owned();
    install(&mut engine, &gm, "runner", &archive).await;
    let envelope = invocation("runner", &archive);

    raw_seed(engine.db(), "still-corrupt").await;
    let failed = missing_runner("corrupt")
        .invoke(&mut engine, &envelope, &gm, 10, &source(body))
        .await;
    assert!(
        matches!(failed, Err(RunError::Engine(_))),
        "storage fails before the helper is reached"
    );
    assert_eq!(stored_seed(engine.db()).await, "still-corrupt");
    assert_eq!(audit_count(engine.db()).await, 0);
}

#[tokio::test]
async fn a_fixed_seed_matches_the_independently_computed_dice_audit_golden() {
    const BODY: &str =
        "const r = ctx.dice.roll('2d6+3'); ctx.journal.record('seen', {total: r.total}); 'ok'";
    const INTENT_ID: &str = "018f0000-0000-7000-8000-000000000001";
    const SOURCE_SHA256: &str = "15b643c1cd2011c6e41cb89d45006d91ea947ceda7448cafd901f8209db4634f";
    const PAYLOAD_SHA256: &str = "66100ce2777dc52c5b001e50a659fc6c8e5e5980a203b96a12df36f7ba7642f6";

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("campaign.sqlite");
    let (mut engine, gm) = engine(dir.path()).await;

    // Private campaign entropy fixed to 0..=31 before the guest is invoked.
    let seed: [u8; 32] = std::array::from_fn(|i| i as u8);
    engine.db().init_plugin_entropy_seed(seed).await.unwrap();

    let archive = source(BODY).sha256().to_owned();
    assert_eq!(
        archive, SOURCE_SHA256,
        "the fixture body is the golden source"
    );
    install(&mut engine, &gm, "runner", &archive).await;

    let mut envelope = invocation("runner", &archive);
    envelope.intent_id = IntentId(dnd_protocol::Uuid::parse_str(INTENT_ID).unwrap());

    // The golden payload hash belongs to the original envelope, before it is used.
    let payload_hash_hex: String = envelope
        .payload_hash()
        .0
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    assert_eq!(payload_hash_hex, PAYLOAD_SHA256);

    let first = runner()
        .invoke(&mut engine, &envelope, &gm, 10, &source(BODY))
        .await
        .unwrap();
    let batch = first.batch.expect("the golden run commits");
    let accepted = first.outcome;
    assert_eq!(audit_count(engine.db()).await, 1);

    let recorded = draws(&batch);
    assert_eq!(recorded.len(), 1, "exactly one dice draw is audited");
    let draw = &recorded[0];
    assert_eq!(draw.expression, "2d6+3");
    assert_eq!(draw.offset, 0);
    assert_eq!(draw.bytes, 16);

    // Read the actual audited draw; never fabricate a DTO.
    let terms = &draw.roll.terms;
    assert_eq!(terms.len(), 2);
    assert_eq!(terms[0].subtotal, 3);
    let die_values = terms[0]
        .dice
        .iter()
        .map(|die| die.value)
        .collect::<Vec<_>>();
    assert_eq!(die_values, vec![1u32, 2u32]);
    assert!(terms[0].dice.iter().all(|die| die.kept));

    assert_eq!(terms[1].notation, "3");
    assert_eq!(terms[1].subtotal, 3);
    assert!(!terms[1].negative);
    assert!(terms[1].dice.is_empty());
    assert_eq!(draw.roll.total, 6);

    // The guest journal record must agree with the audited total.
    let record = batch
        .events
        .iter()
        .find_map(|event| match event {
            Event::PluginJournalRecorded { records, .. } => {
                records.iter().find(|record| record.kind == "seen")
            }
            _ => None,
        })
        .expect("guest recorded total");
    assert_eq!(record.payload["total"].as_i64(), Some(6));

    let before = engine.state().clone();
    engine
        .db()
        .rebuild_projection(&std::collections::BTreeSet::new())
        .await
        .unwrap();
    assert_eq!(engine.db().load_state().await.unwrap().0, before);
    assert_eq!(audit_count(engine.db()).await, 1);
    assert_eq!(engine.db().plugin_entropy_seed().await.unwrap(), Some(seed));

    engine.close().await.unwrap();

    let db = CampaignDb::open(&path, 20).await.unwrap().0;
    let mut reopened =
        CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(21)), 20)
            .await
            .unwrap();
    let retry = missing_runner("golden-retry")
        .invoke(&mut reopened, &envelope, &gm, 30, &source(BODY))
        .await
        .unwrap();
    assert_eq!(retry.outcome, accepted);
    assert!(retry.batch.is_none(), "a receipt returns no batch");
    assert_eq!(audit_count(reopened.db()).await, 1);
}
