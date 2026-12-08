//! One plugin run through the real pipeline: real SQLite file, real helper process.
//!
//! These tests need the `dnd-plugin-helper` binary that `cargo test --workspace` builds with
//! `dnd-plugin-host`. Running this package alone requires
//! `cargo build -p dnd-plugin-host --bin dnd-plugin-helper` first; the helper lookup fails loudly
//! instead of silently skipping.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use dnd_db::{CampaignDb, CampaignEngine};
use dnd_game_core::{Actor, IntentWindow, SplitMix64};
use dnd_plugin_adapter::EffectLimits;
use dnd_plugin_host::{GuestOutcome, HostError};
use dnd_plugin_runner::{RunError, Runner};
use dnd_protocol::{Event, Intent, IntentOutcome, RejectReason, Role, UserId};

use support::*;

#[tokio::test]
async fn a_run_commits_store_and_journal_facts_with_one_receipt() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = engine(dir.path()).await;
    let body = "ctx.store.set('hp', 7); ctx.journal.record('note', {seen: true}); 'ok'";
    let src = source(body);
    let archive = src.sha256().to_owned();
    install(&mut engine, &gm, "runner", &archive).await;
    let envelope = invocation("runner", &archive);

    let result = run(&mut engine, &gm, &envelope, body).await.unwrap();

    let IntentOutcome::Accepted { seq } = result.outcome else {
        panic!("a successful run is accepted, got {:?}", result.outcome);
    };
    let batch = result
        .batch
        .expect("a run that wrote facts returns its batch");
    assert_eq!(seq, batch.last_seq());
    assert_eq!(batch.caused_by, Some(envelope.intent_id));
    assert_eq!(batch.events.len(), 2);
    assert!(matches!(batch.events[0], Event::PluginStoreChanged { .. }));
    assert!(matches!(
        batch.events[1],
        Event::PluginJournalRecorded { .. }
    ));
    assert_eq!(
        store_rows(&engine, &archive).get("hp"),
        Some(&serde_json::json!(7))
    );
}

#[tokio::test]
async fn an_empty_run_gets_a_durable_receipt_and_is_not_executed_twice() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = engine(dir.path()).await;
    let archive = source("'no facts'").sha256().to_owned();
    install(&mut engine, &gm, "runner", &archive).await;
    let envelope = invocation("runner", &archive);

    let first = run(&mut engine, &gm, &envelope, "'no facts'")
        .await
        .unwrap();
    let IntentOutcome::Accepted { seq } = first.outcome else {
        panic!("an accepted no-op is accepted");
    };
    assert!(first.batch.unwrap().events.is_empty());

    // The same envelope again: the receipt answers, the guest does not run.
    let second = run(&mut engine, &gm, &envelope, "'different body'")
        .await
        .unwrap();
    assert_eq!(second.outcome, IntentOutcome::Accepted { seq });
    assert!(second.batch.is_none());

    // And after a restart, from the stored receipt alone.
    drop(engine);
    let db = CampaignDb::open(&dir.path().join("campaign.sqlite"), 20)
        .await
        .unwrap()
        .0;
    let mut reopened =
        CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(3)), 20)
            .await
            .unwrap();
    let third = run(&mut reopened, &gm, &envelope, "'changed again'")
        .await
        .unwrap();
    assert_eq!(third.outcome, IntentOutcome::Accepted { seq });
    assert!(third.batch.is_none());
}

#[tokio::test]
async fn the_same_intent_id_with_other_data_is_reused_not_rerun() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = engine(dir.path()).await;
    let archive = source("'ok'").sha256().to_owned();
    install(&mut engine, &gm, "runner", &archive).await;
    let mut envelope = invocation("runner", &archive);
    run(&mut engine, &gm, &envelope, "'ok'").await.unwrap();

    envelope.intent = Intent::InvokePluginEntrypoint {
        plugin_id: "runner".into(),
        entrypoint: "server".into(),
        input: "{\"other\":true}".into(),
        expected_archive_sha256: archive.clone(),
    };
    let reused = run(&mut engine, &gm, &envelope, "'ok'").await.unwrap();
    assert_eq!(
        reused.outcome,
        IntentOutcome::Rejected {
            reason: RejectReason::IntentIdReused
        }
    );
    assert!(reused.batch.is_none());
}

#[tokio::test]
async fn a_package_hash_mismatch_never_reaches_the_guest() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = engine(dir.path()).await;
    let body = "ctx.store.set('hp', 1); 'ok'";
    let installed = source(body).sha256().to_owned();
    install(&mut engine, &gm, "runner", &installed).await;
    let mut envelope = invocation("runner", &installed);
    envelope.intent = Intent::InvokePluginEntrypoint {
        plugin_id: "runner".into(),
        entrypoint: "server".into(),
        input: "{}".into(),
        expected_archive_sha256: "cd".repeat(32),
    };

    let refused = run(&mut engine, &gm, &envelope, body).await;
    // The refused envelope carries a different payload, so a real refusal is returned, not a
    // repeat: the pin is checked before any guest process starts.
    match refused {
        Ok(result) => {
            assert_eq!(
                result.outcome,
                IntentOutcome::Rejected {
                    reason: RejectReason::invalid("expected_archive_sha256")
                }
            );
            assert!(result.batch.is_none());
        }
        Err(RunError::Host(HostError::HelperUnavailable(_))) => panic!("the guest must not run"),
        Err(other) => panic!("unexpected failure: {other}"),
    }
    assert!(store_rows(&engine, &installed).is_empty());
}

#[tokio::test]
async fn only_game_masters_may_run_plugins() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = engine(dir.path()).await;
    let body = "ctx.store.set('hp', 1); 'ok'";
    let archive = source(body).sha256().to_owned();
    install(&mut engine, &gm, "runner", &archive).await;
    let envelope = invocation("runner", &archive);

    for role in [Role::Player, Role::Spectator] {
        let actor = Actor {
            user_id: UserId::new_v7(),
            role,
        };
        let result = run(&mut engine, &actor, &envelope, body).await.unwrap();
        assert_eq!(
            result.outcome,
            IntentOutcome::Rejected {
                reason: RejectReason::Forbidden
            },
            "{role:?}"
        );
        assert!(result.batch.is_none());
    }
    assert!(store_rows(&engine, &archive).is_empty());
}

#[tokio::test]
async fn an_uninstalled_plugin_is_not_found() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = engine(dir.path()).await;
    let envelope = invocation("absent", source("'ok'").sha256());
    let result = run(&mut engine, &gm, &envelope, "'ok'").await.unwrap();
    assert_eq!(
        result.outcome,
        IntentOutcome::Rejected {
            reason: RejectReason::NotFound
        }
    );
}

#[tokio::test]
async fn a_guest_exception_is_a_guest_failure_with_nothing_written() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = engine(dir.path()).await;
    let body = "throw new Error('nope')";
    let archive = source(body).sha256().to_owned();
    install(&mut engine, &gm, "runner", &archive).await;
    let envelope = invocation("runner", &archive);

    let error = run(&mut engine, &gm, &envelope, body).await.unwrap_err();
    match error {
        RunError::Guest { outcome, detail } => {
            assert_eq!(outcome, GuestOutcome::GuestException);
            assert!(detail.contains("nope"), "{detail}");
        }
        other => panic!("expected a guest failure, got {other}"),
    }
    assert!(store_rows(&engine, &archive).is_empty());
    // Nothing was accepted, so the same envelope can still run later.
    assert!(
        run(&mut engine, &gm, &envelope, "'ok'")
            .await
            .unwrap()
            .batch
            .is_some(),
        "a failed run leaves no receipt behind"
    );
}

#[tokio::test]
async fn an_effect_budget_refusal_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = engine(dir.path()).await;
    let body = "ctx.journal.record('a', {}); ctx.journal.record('b', {}); 'ok'";
    let archive = source(body).sha256().to_owned();
    install(&mut engine, &gm, "runner", &archive).await;
    let envelope = invocation("runner", &archive);

    let tight = Runner::new(
        host(),
        "campaign-a",
        EffectLimits::new(1, 64 * 1024).unwrap(),
    );
    let error = tight
        .invoke(&mut engine, &envelope, &gm, 10, &source(body))
        .await
        .unwrap_err();
    assert!(
        matches!(error, RunError::Prepare(_)),
        "expected a prepare refusal, got {error}"
    );
    assert!(store_rows(&engine, &archive).is_empty());
}

#[tokio::test]
async fn the_guest_sees_only_the_personal_view() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = engine(dir.path()).await;
    let body = "const keys = Object.keys(ctx.view).sort().join(','); ctx.journal.record('keys', {keys}); 'ok'";
    let archive = source(body).sha256().to_owned();
    install(&mut engine, &gm, "runner", &archive).await;
    let envelope = invocation("runner", &archive);

    // The snapshot is a JSON object the guest may read; it must contain the campaign shape and
    // the plugin identity, not a live pointer or the whole database.
    let result = run(&mut engine, &gm, &envelope, body).await.unwrap();
    let batch = result.batch.unwrap();
    let records = batch
        .events
        .iter()
        .find_map(|event| match event {
            Event::PluginJournalRecorded { records, .. } => Some(records),
            _ => None,
        })
        .expect("the run records its journal entry");
    let keys = records[0].payload["keys"].as_str().unwrap();
    assert!(keys.contains("maps"), "{keys}");
    assert!(keys.contains("characters"), "{keys}");
}

#[tokio::test]
async fn a_roll_is_audited_once_and_matches_what_the_guest_saw() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = engine(dir.path()).await;
    // The guest rolls, then records what it saw; both must describe the same roll.
    let body = "const r = ctx.dice.roll('1d6'); ctx.journal.record('seen', {total: r.total}); 'ok'";
    let archive = source(body).sha256().to_owned();
    install(&mut engine, &gm, "runner", &archive).await;
    let envelope = invocation("runner", &archive);

    let batch = run(&mut engine, &gm, &envelope, body)
        .await
        .unwrap()
        .batch
        .expect("a roll produces facts");

    let audits: Vec<_> = batch
        .events
        .iter()
        .filter_map(|event| match event {
            Event::PluginDiceRolled { draws, .. } => Some(draws),
            _ => None,
        })
        .collect();
    assert_eq!(audits.len(), 1, "exactly one audit fact per run");
    assert_eq!(audits[0].len(), 1);
    let rolled = audits[0][0].roll.total;
    assert!((1..=6).contains(&rolled), "1d6 total was {rolled}");

    let seen = batch
        .events
        .iter()
        .find_map(|event| match event {
            Event::PluginJournalRecorded { records, .. } => records
                .iter()
                .find(|record| record.kind == "seen")
                .map(|record| record.payload["total"].as_i64().unwrap()),
            _ => None,
        })
        .expect("the guest recorded what it saw");
    assert_eq!(seen, rolled, "the audit and the guest describe one roll");
}

#[tokio::test]
async fn a_retry_after_restart_returns_the_stored_roll_without_a_second_audit() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = engine(dir.path()).await;
    let body = "ctx.dice.roll('2d6'); 'ok'";
    let archive = source(body).sha256().to_owned();
    install(&mut engine, &gm, "runner", &archive).await;
    let envelope = invocation("runner", &archive);

    let first = run(&mut engine, &gm, &envelope, body).await.unwrap();
    let IntentOutcome::Accepted { seq } = first.outcome else {
        panic!("a roll run is accepted");
    };
    drop(engine);

    let db = CampaignDb::open(&dir.path().join("campaign.sqlite"), 30)
        .await
        .unwrap()
        .0;
    let audits: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM event_log WHERE event LIKE '%plugin_dice_rolled%'",
    )
    .fetch_one(db.pool())
    .await
    .unwrap();
    assert_eq!(audits, 1);

    let mut reopened =
        CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(5)), 30)
            .await
            .unwrap();
    let second = run(&mut reopened, &gm, &envelope, body).await.unwrap();
    assert_eq!(second.outcome, IntentOutcome::Accepted { seq });
    assert!(second.batch.is_none(), "the guest must not run again");

    let after: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM event_log WHERE event LIKE '%plugin_dice_rolled%'",
    )
    .fetch_one(reopened.db().pool())
    .await
    .unwrap();
    assert_eq!(after, 1, "a retry adds no second audit");
}

#[tokio::test]
async fn a_failed_run_leaves_no_audit_behind() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = engine(dir.path()).await;
    // Rolls, then throws: the whole batch must be discarded, audit included.
    let body = "ctx.dice.roll('1d20'); throw new Error('after the roll')";
    let archive = source(body).sha256().to_owned();
    install(&mut engine, &gm, "runner", &archive).await;
    let envelope = invocation("runner", &archive);

    assert!(run(&mut engine, &gm, &envelope, body).await.is_err());
    let audits: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM event_log WHERE event LIKE '%plugin_dice_rolled%'",
    )
    .fetch_one(engine.db().pool())
    .await
    .unwrap();
    assert_eq!(audits, 0);
}
