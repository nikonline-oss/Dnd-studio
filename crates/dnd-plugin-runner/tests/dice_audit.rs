//! Dice audit across real guest runs, commits and restarts.
//!
//! These tests use the real helper process and a real SQLite file. Entropy is fresh per attempt
//! (ADR-0079), so rolls are not compared for equality across runs: what must hold is that each
//! accepted run records exactly one audit, that the audit matches what the guest saw, that a
//! failed commit records nothing, and that an accepted retry is recalled without a guest.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use dnd_db::{CampaignDb, CampaignEngine};
use dnd_game_core::{IntentWindow, SplitMix64};
use dnd_plugin_host::GuestOutcome;
use dnd_plugin_runner::RunError;
use dnd_protocol::{
    Event, EventBatch, Intent, IntentOutcome, RejectReason, plugin_store::PluginDiceDraw,
};

use support::*;

fn guest_parts(error: RunError) -> (GuestOutcome, String) {
    match error {
        RunError::Guest { outcome, detail } => (outcome, detail),
        other => panic!("expected guest failure, got {other}"),
    }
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

async fn audit_count(db: &CampaignDb) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM event_log WHERE event LIKE '%plugin_dice_rolled%'")
        .fetch_one(db.pool())
        .await
        .unwrap()
}

/// The total the guest itself recorded, which must equal the audited roll.
fn recorded_total(batch: &EventBatch) -> i64 {
    batch
        .events
        .iter()
        .find_map(|event| match event {
            Event::PluginJournalRecorded { records, .. } => records
                .iter()
                .find(|record| record.kind == "seen")
                .and_then(|record| record.payload["total"].as_i64()),
            _ => None,
        })
        .expect("the guest recorded the total it saw")
}

#[tokio::test]
async fn a_guest_that_rolls_then_throws_leaves_no_audit_and_can_retry() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = engine(dir.path()).await;
    let roll_and_throw = "const r = ctx.dice.roll('1d6'); throw new Error('after ' + r.total)";
    let archive = source(roll_and_throw).sha256().to_owned();
    install(&mut engine, &gm, "runner", &archive).await;
    let envelope = invocation("runner", &archive);
    let shared = runner();

    for attempt in 0..2 {
        let error = shared
            .invoke(
                &mut engine,
                &envelope,
                &gm,
                10 + attempt,
                &source(roll_and_throw),
            )
            .await
            .unwrap_err();
        let (outcome, detail) = guest_parts(error);
        assert_eq!(outcome, GuestOutcome::GuestException);
        assert!(detail.contains("after"), "{detail}");
    }
    assert_eq!(
        audit_count(engine.db()).await,
        0,
        "a failed run audits nothing"
    );

    // The same intent id is still free: nothing was accepted, so a fixed body now commits.
    let fixed = source("ctx.dice.roll('1d6'); 'ok'");
    let accepted = runner()
        .invoke(&mut engine, &envelope, &gm, 20, &fixed)
        .await
        .unwrap();
    assert!(
        accepted.batch.is_some(),
        "a failed attempt leaves no receipt behind"
    );
}

#[tokio::test]
async fn a_failed_audit_insert_changes_nothing_and_the_retry_records_one_roll() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = engine(dir.path()).await;
    let body = "ctx.store.set('pending', 7); const r = ctx.dice.roll('3d6'); ctx.journal.record('seen', {total: r.total}); 'ok'";
    let archive = source(body).sha256().to_owned();
    install(&mut engine, &gm, "runner", &archive).await;
    let envelope = invocation("runner", &archive);

    sqlx::query(
        "CREATE TRIGGER fail_dice_audit BEFORE INSERT ON event_log \
         WHEN NEW.event LIKE '%plugin_dice_rolled%' \
         BEGIN SELECT RAISE(FAIL, 'dice audit blocked'); END",
    )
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
        "the audit insert fails as a storage error"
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

    // With the fault removed, the retry commits: fresh entropy, exactly one audit, and the
    // audit agrees with the total the guest recorded.
    sqlx::query("DROP TRIGGER fail_dice_audit")
        .execute(engine.db().pool())
        .await
        .unwrap();
    let retried = runner()
        .invoke(&mut engine, &envelope, &gm, 20, &source(body))
        .await
        .unwrap();
    let batch = retried.batch.expect("the retried run commits");
    assert_eq!(audit_count(engine.db()).await, 1);
    let audited = draws(&batch);
    assert_eq!(audited.len(), 1);
    assert_eq!(audited[0].roll.total, recorded_total(&batch));
}

#[tokio::test]
async fn an_accepted_retry_is_recalled_before_the_helper() {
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
    let accepted = first.outcome;
    assert_eq!(draws(&first.batch.expect("the first run commits")).len(), 1);
    engine.close().await.unwrap();

    let db = CampaignDb::open(&path, 20).await.unwrap().0;
    let mut reopened =
        CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(11)), 20)
            .await
            .unwrap();

    // A helper that cannot start proves the recall answered before any guest work.
    let retry = missing_runner("retry")
        .invoke(&mut reopened, &envelope, &gm, 30, &source(body))
        .await
        .unwrap();
    assert_eq!(retry.outcome, accepted);
    assert!(retry.batch.is_none(), "a receipt returns no batch");
    assert_eq!(audit_count(reopened.db()).await, 1, "no second audit");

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
async fn each_accepted_run_audits_what_the_guest_saw_and_survives_a_rebuild() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("campaign.sqlite");
    let (mut engine, gm) = engine(dir.path()).await;
    let body =
        "const r = ctx.dice.roll('2d6+3'); ctx.journal.record('seen', {total: r.total}); 'ok'";
    let archive = source(body).sha256().to_owned();
    install(&mut engine, &gm, "runner", &archive).await;

    // Two independent intents: each commits its own audit, and both agree with the guest.
    for attempt in 0..2 {
        let envelope = invocation("runner", &archive);
        let batch = runner()
            .invoke(&mut engine, &envelope, &gm, 10 + attempt, &source(body))
            .await
            .unwrap()
            .batch
            .expect("each fresh intent commits");
        let audited = draws(&batch);
        assert_eq!(audited.len(), 1);
        assert_eq!(audited[0].expression, "2d6+3");
        assert_eq!(audited[0].roll.terms.len(), 2);
        assert_eq!(audited[0].roll.total, recorded_total(&batch));
    }
    assert_eq!(audit_count(engine.db()).await, 2);

    let before = engine.state().clone();
    engine
        .db()
        .rebuild_projection(&std::collections::BTreeSet::new())
        .await
        .unwrap();
    assert_eq!(engine.db().load_state().await.unwrap().0, before);
    assert_eq!(audit_count(engine.db()).await, 2);
    engine.close().await.unwrap();

    // The audit is part of the journal, so it is there after the file is reopened.
    let db = CampaignDb::open(&path, 30).await.unwrap().0;
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM event_log WHERE event LIKE '%plugin_dice_rolled%'"
        )
        .fetch_one(db.pool())
        .await
        .unwrap(),
        2
    );
}
