//! The dice audit is a private GM-side event: it advances sequences, changes no state,
//! and never appears in any recipient's snapshot.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use dnd_game_core::{
    ForPlayers, GameState, JournalChain, StateCheckpoint, evolve_all, filter_for_players,
    may_change_visibility, snapshot_for, state_hash,
};
use dnd_protocol::{
    DiceRollDto, DiceTermDto, Event, EventBatch, Role, Seq, UserId, plugin_store::PluginDiceDraw,
};

const PRIVATE_MARKER: &str = "1737001";

fn dice_event() -> Event {
    Event::PluginDiceRolled {
        plugin_sha256: "a".repeat(64),
        draws: vec![PluginDiceDraw {
            expression: PRIVATE_MARKER.to_string(),
            offset: 0,
            bytes: 0,
            roll: DiceRollDto {
                expression: PRIVATE_MARKER.to_string(),
                total: 1737001,
                terms: vec![DiceTermDto {
                    negative: false,
                    notation: PRIVATE_MARKER.to_string(),
                    subtotal: 1737001,
                    dice: vec![],
                }],
            },
        }],
    }
}

fn event_batch(seq: i64, events: Vec<Event>) -> EventBatch {
    EventBatch {
        seq: Seq(seq),
        caused_by: None,
        events,
    }
}

#[test]
fn audit_only_and_mixed_batches_redact_the_same_sequences_and_counts() {
    let before = GameState::new("Dice audit");
    let mut after = before.clone();
    let audit_only = event_batch(10, vec![dice_event(), dice_event()]);
    evolve_all(&mut after, &audit_only.events);
    assert!(!may_change_visibility(&audit_only));
    let ForPlayers::Batch(cheap) = filter_for_players(&before, &after, &audit_only) else {
        panic!("the dice audit is a cheap private fact")
    };
    assert_eq!(cheap.seq, audit_only.seq);
    assert_eq!(cheap.last_seq(), audit_only.last_seq());
    assert_eq!(cheap.events, vec![Event::Redacted, Event::Redacted]);

    let mut mixed_after = before.clone();
    let scene = Event::SceneEnded {
        by: UserId::new_v7(),
    };
    let mixed = event_batch(10, vec![dice_event(), scene.clone(), dice_event()]);
    evolve_all(&mut mixed_after, &mixed.events);
    assert!(may_change_visibility(&mixed));
    let ForPlayers::Batch(normal) = filter_for_players(&before, &mixed_after, &mixed) else {
        panic!("a scene boundary does not change player visibility")
    };
    assert_eq!(normal.seq, mixed.seq);
    assert_eq!(normal.last_seq(), mixed.last_seq());
    assert_eq!(normal.events.len(), mixed.events.len());
    assert_eq!(normal.events, vec![Event::Redacted, scene, Event::Redacted]);
}

#[test]
fn the_audit_changes_no_state_hash_or_checkpoint() {
    let before = GameState::new("Dice audit");
    let mut after = before.clone();
    let batch = event_batch(7, vec![dice_event(), dice_event()]);
    evolve_all(&mut after, &batch.events);
    assert_eq!(before, after);
    assert_eq!(state_hash(&before), state_hash(&after));

    let checkpoint_before =
        StateCheckpoint::capture(&before, batch.last_seq(), JournalChain::genesis());
    let checkpoint_after =
        StateCheckpoint::capture(&after, batch.last_seq(), JournalChain::genesis());
    assert_eq!(checkpoint_before.state, checkpoint_after.state);
}

#[test]
fn no_snapshot_contains_the_audit_or_its_private_marker() {
    let before = GameState::new("Dice audit");
    let mut after = before.clone();
    let batch = event_batch(9, vec![dice_event()]);
    evolve_all(&mut after, &batch.events);

    for role in [Role::Gm, Role::CoGm, Role::Player, Role::Spectator] {
        let text =
            serde_json::to_string(&snapshot_for(role, &after, batch.last_seq(), [])).unwrap();
        assert!(
            !text.contains(PRIVATE_MARKER),
            "role {role:?} leaked the marker"
        );
        assert!(
            !text.contains("plugin_dice"),
            "role {role:?} leaked the audit"
        );
    }

    // The raw source event itself carries the audit. This only checks serialization shape,
    // not any network or GM delivery path.
    let raw = serde_json::to_string(&dice_event()).unwrap();
    assert!(raw.contains(PRIVATE_MARKER));
}
