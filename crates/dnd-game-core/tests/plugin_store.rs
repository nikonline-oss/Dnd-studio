//! Private authoritative rows have one representation in memory and on disk.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use dnd_game_core::{GameState, evolve, players_state};
use dnd_protocol::{Event, plugin_store::PluginStoreChange};
use serde_json::json;

#[test]
fn deleting_the_last_key_or_an_absent_key_leaves_no_empty_namespace() {
    let mut state = GameState::new("Store");
    let namespace = "a".repeat(64);
    let deleted = Event::PluginStoreChanged {
        plugin_sha256: namespace.clone(),
        changes: vec![PluginStoreChange::Delete {
            key: "value".into(),
        }],
    };
    evolve(&mut state, &deleted);
    assert!(state.plugin_store.is_empty());
    evolve(
        &mut state,
        &Event::PluginStoreChanged {
            plugin_sha256: namespace,
            changes: vec![PluginStoreChange::Set {
                key: "value".into(),
                value: json!(null),
            }],
        },
    );
    evolve(&mut state, &deleted);
    assert!(state.plugin_store.is_empty());
}

#[test]
fn the_public_players_state_clears_private_store_rows() {
    let mut state = GameState::new("Store");
    state.plugin_store.insert(
        "a".repeat(64),
        [("secret".into(), json!("SECRET_PLUGIN_STORE"))].into(),
    );
    let public = players_state(&state);
    assert!(public.plugin_store.is_empty());
    assert!(
        !serde_json::to_string(&public)
            .unwrap()
            .contains("SECRET_PLUGIN_STORE")
    );
    assert_eq!(state.plugin_store.len(), 1);
}

#[test]
fn private_facts_are_redacted_with_the_same_sequences_and_never_enter_snapshots() {
    use dnd_game_core::{ForPlayers, filter_for_players, may_change_visibility, snapshot_for};
    use dnd_protocol::{EventBatch, Role, Seq, plugin_store::PluginJournalRecord};
    let before = GameState::new("Private");
    let mut after = before.clone();
    let batch = EventBatch {
        seq: Seq(42),
        caused_by: None,
        events: vec![
            Event::PluginStoreChanged {
                plugin_sha256: "a".repeat(64),
                changes: vec![PluginStoreChange::Set {
                    key: "secret".into(),
                    value: json!("SECRET_PLUGIN_STORE"),
                }],
            },
            Event::PluginJournalRecorded {
                plugin_sha256: "a".repeat(64),
                records: vec![PluginJournalRecord {
                    kind: "secret".into(),
                    payload: json!("SECRET_PLUGIN_JOURNAL"),
                }],
            },
        ],
    };
    dnd_game_core::evolve_all(&mut after, &batch.events);
    assert!(!may_change_visibility(&batch));
    let ForPlayers::Batch(filtered) = filter_for_players(&before, &after, &batch) else {
        panic!("private facts do not change visibility")
    };
    assert_eq!(filtered.seq, batch.seq);
    assert_eq!(filtered.last_seq(), batch.last_seq());
    assert_eq!(filtered.events, [Event::Redacted, Event::Redacted]);
    // A non-cheap fact in the same batch must use the normal filter without exposing the store.
    let boundary = Event::SceneEnded {
        by: dnd_protocol::UserId::new_v7(),
    };
    let mut mixed = batch.clone();
    mixed.events.push(boundary.clone());
    assert!(may_change_visibility(&mixed));
    let ForPlayers::Batch(filtered) = filter_for_players(&before, &after, &mixed) else {
        panic!("a scene boundary does not change player visibility")
    };
    assert_eq!(
        filtered.events,
        [Event::Redacted, Event::Redacted, boundary]
    );
    assert_eq!(filtered.last_seq(), mixed.last_seq());
    for role in [Role::Gm, Role::CoGm, Role::Player, Role::Spectator] {
        let text =
            serde_json::to_string(&snapshot_for(role, &after, batch.last_seq(), [])).unwrap();
        assert!(!text.contains("SECRET_PLUGIN"));
        assert!(!text.contains("plugin_store"));
    }
    let checkpoint = dnd_game_core::StateCheckpoint::capture(
        &after,
        batch.last_seq(),
        dnd_game_core::JournalChain::genesis(),
    );
    assert_eq!(checkpoint.state.plugin_store, after.plugin_store);
    assert_ne!(
        dnd_game_core::state_hash(&before),
        dnd_game_core::state_hash(&after)
    );
}

#[test]
fn invoke_is_fail_closed_for_every_role_without_rng_or_state_changes() {
    use dnd_game_core::{Actor, GameRng, apply};
    use dnd_protocol::{Intent, IntentEnvelope, IntentId, Role, UserId};
    struct Counting(usize);
    impl GameRng for Counting {
        fn next_u64(&mut self) -> u64 {
            self.0 += 1;
            0
        }
    }
    let state = GameState::new("No guest");
    let saved = state.clone();
    let envelope = IntentEnvelope {
        intent_id: IntentId::new_v7(),
        expected_version: None,
        ts_ms: 0,
        intent: Intent::InvokePluginEntrypoint {
            plugin_id: "source".into(),
            entrypoint: "server".into(),
            input: "{}".into(),
            expected_archive_sha256: "a".repeat(64),
        },
    };
    for role in [Role::Gm, Role::CoGm, Role::Player, Role::Spectator] {
        let mut rng = Counting(0);
        assert!(
            apply(
                &state,
                &envelope,
                &Actor {
                    user_id: UserId::new_v7(),
                    role
                },
                &mut rng
            )
            .is_err()
        );
        assert_eq!(rng.0, 0);
        assert_eq!(state, saved);
    }
}
