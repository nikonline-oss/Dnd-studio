//! Private requests must have the same contents and numbering live and after a reconnect.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;

use dnd_db::{CampaignDb, CampaignEngine, LocalUser};
use dnd_game_core::{ForPlayers, IntentWindow, SplitMix64, filter_for_players};
use dnd_protocol::*;

use super::delta;
use crate::session::Broadcast;
use crate::session::personal_events;

#[tokio::test]
async fn private_requests_match_live_replay_and_owner_changes_require_a_snapshot() {
    let dir = tempfile::tempdir().unwrap();
    let gm = LocalUser {
        id: UserId::new_v7(),
        name: "GM".into(),
        role: Role::Gm,
    };
    let db = CampaignDb::create(&dir.path().join("campaign.sqlite"), "Privacy", &gm, 0)
        .await
        .unwrap();
    let mut engine =
        CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(1)), 0)
            .await
            .unwrap();
    let owner = UserId::new_v7();
    let other = UserId::new_v7();
    let mut character = CharacterDto {
        id: CharacterId::new_v7(),
        kind: CharacterKind::Pc,
        name: "Hero".into(),
        owner: Some(owner),
        status: CharacterStatus::Active,
        sheet_json: r#"{"notes":"secret"}"#.into(),
        conditions: vec![],
        version: Version(1),
    };
    engine
        .commit_events(
            vec![
                Event::UserJoined {
                    user: UserDto {
                        id: owner,
                        name: "Owner".into(),
                        role: Role::Player,
                    },
                },
                Event::UserJoined {
                    user: UserDto {
                        id: other,
                        name: "Other".into(),
                        role: Role::Player,
                    },
                },
                Event::CharacterCreated {
                    character: character.clone(),
                },
            ],
            Some(gm.id),
            0,
        )
        .await
        .unwrap();
    let from = engine.last_seq();
    let before = engine.state().clone();
    let checkpoint = (from, before.clone());
    let request: RollRequestDto = serde_json::from_value(serde_json::json!({
        "id": RollRequestId::new_v7(), "label":"Private trap", "trigger":TriggerId::new_v7(),
        "character":character.id, "token":null, "dice":"1d20", "hit":null,
        "resource":"hp", "damage_dice":"1d6", "heal":false,
        "status":"pending", "total":null,"delta":null,"version":1
    }))
    .unwrap();
    let full = engine
        .commit_events(
            vec![Event::RollRequested {
                request: request.clone(),
            }],
            Some(gm.id),
            1,
        )
        .await
        .unwrap();
    let ForPlayers::Batch(public) = filter_for_players(&before, engine.state(), &full) else {
        panic!("a private request must remain an ordered batch");
    };
    let broadcast = Broadcast {
        full: full.clone(),
        players: ForPlayers::Batch(public.clone()),
        request_owners: BTreeMap::from([(request.id, Some(owner))]),
    };

    for (role, user, sees_full) in [
        (Role::Gm, gm.id, true),
        (Role::CoGm, other, true),
        (Role::Player, owner, true),
        (Role::Player, other, false),
        (Role::Spectator, owner, false),
    ] {
        let replay = delta(&engine, Some(&checkpoint), from, role, Some(user))
            .await
            .unwrap();
        let expected = if sees_full {
            full.events.clone()
        } else {
            vec![Event::Redacted]
        };
        assert_eq!(replay.seq, from.next());
        assert_eq!(replay.events, expected, "replay for {role:?}");
        let live = if matches!(role, Role::Gm | Role::CoGm) {
            full.clone()
        } else {
            personal_events(&public, &broadcast, role, user)
        };
        assert_eq!(replay, live, "live and replay for {role:?}");
    }

    // Changing access anywhere in the missed range must invalidate that range for players.
    character.owner = Some(other);
    character.version = Version(2);
    engine
        .commit_events(vec![Event::CharacterUpdated { character }], Some(gm.id), 2)
        .await
        .unwrap();
    for user in [owner, other] {
        assert!(
            delta(&engine, Some(&checkpoint), from, Role::Player, Some(user))
                .await
                .is_none()
        );
    }
    engine.close().await.unwrap();
}
