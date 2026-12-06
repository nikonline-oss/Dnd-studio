//! EV-2.4b: `event.void` — authorisation, the audit event and the rebuild it forces.
//!
//! The properties: undo is a fact in the journal, the undone facts disappear from the tables, a
//! checkpoint taken over undone facts is dropped, and a repeat is idempotent.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use dnd_db::{CampaignDb, CampaignEngine, LocalUser};
use dnd_game_core::{Actor, IntentWindow, SplitMix64};
use dnd_protocol::*;

async fn campaign(dir: &std::path::Path) -> (CampaignEngine, LocalUser) {
    let gm = LocalUser {
        id: UserId::new_v7(),
        name: "GM".into(),
        role: Role::Gm,
    };
    let db = CampaignDb::create(&dir.join("campaign.sqlite"), "Undo", &gm, 0)
        .await
        .unwrap();
    let engine = CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(11)), 0)
        .await
        .unwrap();
    (engine, gm)
}

fn actor(user: &LocalUser) -> Actor {
    Actor {
        user_id: user.id,
        role: user.role,
    }
}

fn create_map(name: &str) -> IntentEnvelope {
    IntentEnvelope {
        intent_id: IntentId::new_v7(),
        expected_version: None,
        ts_ms: 1,
        intent: Intent::CreateMap {
            id: MapId::new_v7(),
            name: name.into(),
            description: String::new(),
            background_asset_id: None,
            width: 1000,
            height: 800,
            grid: Grid::default(),
            visible_to_players: true,
        },
    }
}

fn void(target: i64, last: i64, retroactive: bool) -> IntentEnvelope {
    IntentEnvelope {
        intent_id: IntentId::new_v7(),
        expected_version: None,
        ts_ms: 2,
        intent: Intent::VoidBatch {
            target_seq: Seq(target),
            last_seq: Seq(last),
            reason: "wrong map".into(),
            retroactive,
        },
    }
}

fn rejected_code(outcome: &IntentOutcome) -> &str {
    match outcome {
        IntentOutcome::Rejected {
            reason: RejectReason::VoidRefused { reason },
        } => reason.as_str(),
        other => panic!("expected a void refusal, got {other:?}"),
    }
}

#[tokio::test]
async fn a_gm_undoes_the_last_batch_and_the_tables_follow() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = campaign(dir.path()).await;
    engine
        .submit(&create_map("Keep"), &actor(&gm), 1)
        .await
        .unwrap();
    engine
        .submit(&create_map("Undo me"), &actor(&gm), 1)
        .await
        .unwrap();
    assert_eq!(engine.state().maps.len(), 2);
    let target = engine.last_seq();

    // A campaign that never closed a scene fails closed for a plain undo (ADR-0065), so the GM
    // crosses the (absent) boundary explicitly.
    let (outcome, batch) = engine
        .submit(&void(target.0, target.0, true), &actor(&gm), 3)
        .await
        .unwrap();
    assert!(
        matches!(outcome, IntentOutcome::Accepted { .. }),
        "{outcome:?}"
    );
    let batch = batch.expect("an applied void reports its batch");
    assert!(matches!(
        batch.events.as_slice(),
        [Event::EventVoided { target_seq, .. }] if *target_seq == target
    ));
    assert_eq!(engine.state().maps.len(), 1);
    assert_eq!(engine.state().maps.values().next().unwrap().name, "Keep");
    // The journal keeps the undone fact: history is not rewritten.
    let journal = engine
        .db()
        .events_between(Seq(0), engine.last_seq())
        .await
        .unwrap();
    assert!(journal.iter().any(|stored| stored.seq == target));
}

#[tokio::test]
async fn the_checkpoint_over_the_undone_facts_is_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = campaign(dir.path()).await;
    engine
        .submit(&create_map("A"), &actor(&gm), 1)
        .await
        .unwrap();
    engine
        .submit(&create_map("B"), &actor(&gm), 1)
        .await
        .unwrap();
    let target = engine.last_seq();
    // A base covering the batch that is about to be undone.
    let stale = dnd_game_core::StateCheckpoint::capture(
        engine.state(),
        target,
        engine.db().journal_chain_at(target).await.unwrap(),
    );
    engine
        .db()
        .save_state_checkpoint(&stale, 0, dnd_db::DEFAULT_CHECKPOINT_RETENTION)
        .await
        .unwrap();
    assert!(
        engine
            .db()
            .latest_state_checkpoint()
            .await
            .unwrap()
            .unwrap()
            .journal_seq
            == target
    );

    engine
        .submit(&void(target.0, target.0, true), &actor(&gm), 3)
        .await
        .unwrap();
    let latest = engine
        .db()
        .latest_state_checkpoint()
        .await
        .unwrap()
        .unwrap();
    assert!(
        latest.journal_seq < target,
        "a base over undone facts must not survive"
    );
}

#[tokio::test]
async fn only_game_masters_may_undo_and_the_refusal_comes_before_any_lookup() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = campaign(dir.path()).await;
    engine
        .submit(&create_map("A"), &actor(&gm), 1)
        .await
        .unwrap();
    let target = engine.last_seq();
    for role in [Role::Player, Role::Spectator] {
        let outsider = Actor {
            user_id: UserId::new_v7(),
            role,
        };
        // A target that does not exist: the role check still answers first, so a player cannot
        // probe the journal by watching which refusal comes back.
        let (outcome, _) = engine
            .submit(&void(99, 99, false), &outsider, 3)
            .await
            .unwrap();
        assert_eq!(rejected_code(&outcome), "forbidden_role", "{role:?}");
    }
    assert_eq!(engine.state().maps.len(), 1);
    assert_eq!(engine.last_seq(), target);
}

#[tokio::test]
async fn a_missing_target_and_a_crossed_scene_boundary_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = campaign(dir.path()).await;
    engine
        .submit(&create_map("A"), &actor(&gm), 1)
        .await
        .unwrap();
    let (plain, _) = engine
        .submit(
            &void(engine.last_seq().0, engine.last_seq().0, false),
            &actor(&gm),
            3,
        )
        .await
        .unwrap();
    assert_eq!(
        rejected_code(&plain),
        "no_scene_marker",
        "a campaign without a boundary fails closed for a plain undo (ADR-0065)"
    );
    let (outcome, _) = engine
        .submit(&void(50, 50, false), &actor(&gm), 3)
        .await
        .unwrap();
    assert_eq!(rejected_code(&outcome), "unknown_target");

    let (closed, _) = engine
        .submit(
            &IntentEnvelope {
                intent_id: IntentId::new_v7(),
                expected_version: None,
                ts_ms: 2,
                intent: Intent::CloseScene {},
            },
            &actor(&gm),
            3,
        )
        .await
        .unwrap();
    assert!(
        matches!(closed, IntentOutcome::Accepted { .. }),
        "{closed:?}"
    );
    // The boundary is never undoable, by the plain window or retroactively.
    let boundary = engine.last_seq();
    let (outcome, _) = engine
        .submit(&void(boundary.0, boundary.0, true), &actor(&gm), 4)
        .await
        .unwrap();
    assert_eq!(rejected_code(&outcome), "boundary_itself");
}

#[tokio::test]
async fn undo_inside_the_window_is_allowed_and_outside_needs_a_gm() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = campaign(dir.path()).await;
    engine
        .submit(&create_map("A"), &actor(&gm), 1)
        .await
        .unwrap();
    engine
        .submit(
            &IntentEnvelope {
                intent_id: IntentId::new_v7(),
                expected_version: None,
                ts_ms: 1,
                intent: Intent::CloseScene {},
            },
            &actor(&gm),
            2,
        )
        .await
        .unwrap();
    engine
        .submit(&create_map("B"), &actor(&gm), 2)
        .await
        .unwrap();
    let target = engine.last_seq();

    // Inside the open scene, Co-GM may undo.
    let co_gm = Actor {
        user_id: UserId::new_v7(),
        role: Role::CoGm,
    };
    let (outcome, _) = engine
        .submit(&void(target.0, target.0, false), &co_gm, 3)
        .await
        .unwrap();
    assert!(
        matches!(outcome, IntentOutcome::Accepted { .. }),
        "inside the open window a Co-GM may undo: {outcome:?}"
    );
    assert_eq!(engine.state().maps.len(), 1);

    // Before the boundary a plain undo is refused: only a GM, and only explicitly.
    let inside = Seq(1);
    let (refused, _) = engine
        .submit(&void(inside.0, inside.0, false), &actor(&gm), 4)
        .await
        .unwrap();
    assert_eq!(rejected_code(&refused), "outside_window");
    let (retro, _) = engine
        .submit(&void(inside.0, inside.0, true), &actor(&gm), 5)
        .await
        .unwrap();
    assert!(matches!(retro, IntentOutcome::Accepted { .. }), "{retro:?}");
    assert_eq!(engine.state().maps.len(), 0);
}

#[tokio::test]
async fn a_batch_with_surviving_dependents_cannot_be_undone() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = campaign(dir.path()).await;
    engine
        .submit(&create_map("A"), &actor(&gm), 1)
        .await
        .unwrap();
    let first = engine.last_seq();
    engine
        .submit(&create_map("B"), &actor(&gm), 1)
        .await
        .unwrap();

    // `B` is still in the journal, so undoing `A` would strand a fact that depends on it.
    let (outcome, _) = engine
        .submit(&void(first.0, first.0, true), &actor(&gm), 3)
        .await
        .unwrap();
    assert_eq!(rejected_code(&outcome), "dependent_events");
    assert_eq!(engine.state().maps.len(), 2);
}

#[tokio::test]
async fn a_repeated_undo_is_idempotent_and_writes_no_second_event() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = campaign(dir.path()).await;
    engine
        .submit(&create_map("A"), &actor(&gm), 1)
        .await
        .unwrap();
    let target = engine.last_seq();
    let undo = void(target.0, target.0, true);
    let (first, _) = engine.submit(&undo, &actor(&gm), 3).await.unwrap();
    let after_first = engine.last_seq();
    let (second, batch) = engine.submit(&undo, &actor(&gm), 4).await.unwrap();
    assert_eq!(first, second);
    assert!(batch.is_none(), "a repeat applies nothing");
    assert_eq!(engine.last_seq(), after_first);
    assert_eq!(
        engine.db().voided_sequences().await.unwrap().len(),
        1,
        "exactly one undone sequence"
    );
}

#[tokio::test]
async fn the_undo_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = campaign(dir.path()).await;
    engine
        .submit(&create_map("A"), &actor(&gm), 1)
        .await
        .unwrap();
    engine
        .submit(&create_map("B"), &actor(&gm), 1)
        .await
        .unwrap();
    let target = engine.last_seq();
    let undo = void(target.0, target.0, true);
    engine.submit(&undo, &actor(&gm), 3).await.unwrap();
    engine.close().await.unwrap();

    let (db, _report) = CampaignDb::open(&dir.path().join("campaign.sqlite"), 4)
        .await
        .unwrap();
    let mut reopened =
        CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(11)), 4)
            .await
            .unwrap();
    assert_eq!(reopened.state().maps.len(), 1);
    // The accepted undo is recalled from its receipt, not re-applied.
    let (again, batch) = reopened.submit(&undo, &actor(&gm), 5).await.unwrap();
    assert!(batch.is_none());
    assert!(matches!(again, IntentOutcome::Accepted { .. }));
    assert_eq!(reopened.state().maps.len(), 1);
}

#[tokio::test]
async fn closing_a_scene_emits_only_the_boundary() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = campaign(dir.path()).await;
    engine
        .submit(&create_map("A"), &actor(&gm), 1)
        .await
        .unwrap();
    let (_, batch) = engine
        .submit(
            &IntentEnvelope {
                intent_id: IntentId::new_v7(),
                expected_version: None,
                ts_ms: 1,
                intent: Intent::CloseScene {},
            },
            &actor(&gm),
            2,
        )
        .await
        .unwrap();
    let batch = batch.unwrap();
    assert_eq!(batch.events.len(), 1, "the boundary defines one sequence");
    assert!(matches!(batch.events[0], Event::SceneEnded { .. }));
    assert_eq!(
        engine.db().last_scene_end().await.unwrap(),
        Some(engine.last_seq())
    );
}

#[tokio::test]
async fn a_malformed_or_empty_reason_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (mut engine, gm) = campaign(dir.path()).await;
    engine
        .submit(&create_map("A"), &actor(&gm), 1)
        .await
        .unwrap();
    let target = engine.last_seq();
    for intent in [
        Intent::VoidBatch {
            target_seq: Seq(target.0),
            last_seq: Seq(target.0),
            reason: "   ".into(),
            retroactive: false,
        },
        Intent::VoidBatch {
            target_seq: Seq(target.0 + 5),
            last_seq: Seq(target.0),
            reason: "backwards".into(),
            retroactive: false,
        },
        Intent::VoidBatch {
            target_seq: Seq(0),
            last_seq: Seq(target.0),
            reason: "zero".into(),
            retroactive: false,
        },
    ] {
        let (outcome, _) = engine
            .submit(
                &IntentEnvelope {
                    intent_id: IntentId::new_v7(),
                    expected_version: None,
                    ts_ms: 2,
                    intent,
                },
                &actor(&gm),
                3,
            )
            .await
            .unwrap();
        assert!(
            matches!(outcome, IntentOutcome::Rejected { .. }),
            "{outcome:?}"
        );
    }
    assert_eq!(engine.state().maps.len(), 1);
}
