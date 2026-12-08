//! One plugin run through the real pipeline: real SQLite file, real helper process.
//!
//! These tests need the `dnd-plugin-helper` binary that `cargo test --workspace` builds with
//! `dnd-plugin-host`. Running this package alone requires
//! `cargo build -p dnd-plugin-host --bin dnd-plugin-helper` first; the helper lookup fails loudly
//! instead of silently skipping.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use dnd_db::{CampaignDb, CampaignEngine, LocalUser};
use dnd_game_core::{Actor, IntentWindow, SplitMix64};
use dnd_plugin_adapter::EffectLimits;
use dnd_plugin_host::{AllowedSource, GuestOutcome, HelperLocation, Host, HostError, HostPolicy};
use dnd_plugin_runner::{RunError, Runner};
use dnd_protocol::plugin_store::PluginStoreRows;
use dnd_protocol::{
    Event, Intent, IntentEnvelope, IntentId, IntentOutcome, PluginDto, PluginKind, RejectReason,
    Role, UserId,
};

fn helper() -> HelperLocation {
    if let Ok(path) = std::env::var("DND_PLUGIN_HELPER") {
        return HelperLocation::Explicit(PathBuf::from(path));
    }
    let exe = std::env::current_exe().unwrap();
    let target = exe
        .parent()
        .and_then(|deps| deps.parent())
        .expect("target/debug directory");
    let path = target.join(if cfg!(windows) {
        "dnd-plugin-helper.exe"
    } else {
        "dnd-plugin-helper"
    });
    assert!(
        path.is_file(),
        "{} is missing; run `cargo build -p dnd-plugin-host --bin dnd-plugin-helper`",
        path.display()
    );
    HelperLocation::Explicit(path)
}

fn host() -> Arc<Host> {
    let policy = HostPolicy {
        guest_wall_ms: Some(2_000),
        parent_deadline_ms: Some(5_000),
        ..HostPolicy::v0()
    };
    Arc::new(Host::new(policy, helper()).unwrap())
}

async fn engine(dir: &std::path::Path) -> (CampaignEngine, Actor) {
    let gm = LocalUser {
        id: UserId::new_v7(),
        name: "GM".into(),
        role: Role::Gm,
    };
    let db = CampaignDb::create(&dir.join("campaign.sqlite"), "Runs", &gm, 0)
        .await
        .unwrap();
    let engine = CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(11)), 0)
        .await
        .unwrap();
    let actor = Actor {
        user_id: gm.id,
        role: gm.role,
    };
    (engine, actor)
}

fn plugin(id: &str, archive: &str) -> PluginDto {
    PluginDto {
        feature_settings: BTreeMap::new(),
        id: id.to_owned(),
        version: "1.0.0".into(),
        kind: PluginKind::Content,
        name: dnd_protocol::plugin::Label::Text("Runner".into()),
        license: "MIT".into(),
        attribution: None,
        archive_sha256: archive.to_owned(),
        system: None,
        theme: None,
        trigger_templates: Vec::new(),
    }
}

async fn install(engine: &mut CampaignEngine, actor: &Actor, id: &str, archive: &str) {
    engine
        .commit_events(
            vec![Event::PluginInstalled {
                plugin: Box::new(plugin(id, archive)),
            }],
            Some(actor.user_id),
            1,
        )
        .await
        .unwrap();
}

fn invocation(plugin_id: &str, archive: &str) -> IntentEnvelope {
    IntentEnvelope {
        intent_id: IntentId::new_v7(),
        expected_version: None,
        ts_ms: 0,
        intent: Intent::InvokePluginEntrypoint {
            plugin_id: plugin_id.into(),
            entrypoint: "server".into(),
            input: "{}".into(),
            expected_archive_sha256: archive.to_owned(),
        },
    }
}

fn source(body: &str) -> AllowedSource {
    AllowedSource::internal_fixture("runner-fixture", body, 1)
}

fn runner() -> Runner {
    Runner::new(
        host(),
        "campaign-a",
        EffectLimits::new(64, 64 * 1024).unwrap(),
    )
}

async fn run(
    engine: &mut CampaignEngine,
    actor: &Actor,
    envelope: &IntentEnvelope,
    body: &str,
) -> Result<dnd_plugin_runner::RunOutcome, RunError> {
    runner()
        .invoke(engine, envelope, actor, 10, &source(body))
        .await
}

fn store_rows(engine: &CampaignEngine, archive: &str) -> PluginStoreRows {
    engine
        .state()
        .plugin_store
        .get(archive)
        .cloned()
        .unwrap_or_default()
}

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
