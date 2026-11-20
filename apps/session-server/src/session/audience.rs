//! Audience for the session task.

use dnd_game_core::{ForPlayers, GameState};
use dnd_protocol::{Event, EventBatch, UserId};

/// A committed batch for everyone: GM roles take `full`, the others `players`.
#[derive(Debug)]
pub struct Broadcast {
    pub full: EventBatch,
    pub players: ForPlayers,
    pub request_owners: std::collections::BTreeMap<dnd_protocol::RollRequestId, Option<UserId>>,
}

/// Resolve against the state after this batch, including historical state during replay.
pub(super) fn request_owners(
    state: &GameState,
    batch: &EventBatch,
) -> std::collections::BTreeMap<dnd_protocol::RollRequestId, Option<UserId>> {
    batch
        .events
        .iter()
        .filter_map(|event| match event {
            Event::RollRequested { request } | Event::RollRequestUpdated { request } => Some((
                request.id,
                state
                    .characters
                    .get(&request.character)
                    .and_then(|character| character.owner),
            )),
            _ => None,
        })
        .collect()
}

/// Augment a public batch for a player or spectator using ownership captured for this batch.
/// Both callers send the full batch directly to GM roles; this function never reads live state.
pub(crate) fn personal_events(
    public: &dnd_protocol::EventBatch,
    batch: &crate::session::Broadcast,
    role: dnd_protocol::Role,
    user: dnd_protocol::UserId,
) -> dnd_protocol::EventBatch {
    let mut personal = public.clone();
    for (event, full) in personal.events.iter_mut().zip(&batch.full.events) {
        match full {
            dnd_protocol::Event::RollRequested { request }
            | dnd_protocol::Event::RollRequestUpdated { request } => {
                *event = if role == dnd_protocol::Role::Player
                    && batch.request_owners.get(&request.id) == Some(&Some(user))
                {
                    full.clone()
                } else {
                    dnd_protocol::Event::Redacted
                };
            }
            // The shared batch carries public sheets (ADR-0049); the owner gets the full one.
            dnd_protocol::Event::CharacterCreated { character }
            | dnd_protocol::Event::CharacterUpdated { character }
                if character.owner == Some(user) =>
            {
                *event = full.clone();
            }
            _ => {}
        }
    }
    personal
}

#[cfg(test)]
mod personal_event_tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use dnd_protocol::*;
    #[test]
    fn wire_batches_reveal_requests_only_to_the_owner_and_keep_sequence() {
        let owner = UserId::new_v7();
        let request: RollRequestDto = serde_json::from_value(serde_json::json!({
            "id": RollRequestId::new_v7(), "label":"Secret trap", "trigger":TriggerId::new_v7(),
            "character":CharacterId::new_v7(), "token":null, "dice":"1d20", "hit":null,
            "resource":"hp", "damage_dice":"1d6", "heal":false, "status":"pending", "total":null,"delta":null,"version":1
        })).unwrap();
        let full = EventBatch {
            seq: Seq(23),
            caused_by: None,
            events: vec![Event::RollRequested {
                request: request.clone(),
            }],
        };
        let public = EventBatch {
            events: vec![Event::Redacted],
            ..full.clone()
        };
        let broadcast = crate::session::Broadcast {
            full: full.clone(),
            players: ForPlayers::Batch(public.clone()),
            request_owners: std::collections::BTreeMap::from([(request.id, Some(owner))]),
        };
        assert_eq!(
            personal_events(&public, &broadcast, Role::Player, owner),
            full
        );
        for (role, user) in [(Role::Player, UserId::new_v7()), (Role::Spectator, owner)] {
            let seen = personal_events(&public, &broadcast, role, user);
            assert_eq!(seen.seq, Seq(23));
            assert_eq!(seen.events, vec![Event::Redacted]);
            assert!(
                !serde_json::to_string(&seen)
                    .unwrap()
                    .contains("Secret trap")
            );
        }
    }

    #[test]
    fn a_hidden_draft_reaches_its_owner_with_the_full_sheet() {
        let owner = UserId::new_v7();
        let character = CharacterDto {
            id: CharacterId::new_v7(),
            kind: CharacterKind::Pc,
            name: "Draft".into(),
            owner: Some(owner),
            status: CharacterStatus::Draft,
            sheet_json: r#"{"notes":"secret"}"#.into(),
            conditions: Vec::new(),
            version: Version::INITIAL,
        };
        let full = EventBatch {
            seq: Seq(24),
            caused_by: None,
            events: vec![Event::CharacterCreated {
                character: character.clone(),
            }],
        };
        let public = EventBatch {
            events: vec![Event::Redacted],
            ..full.clone()
        };
        let broadcast = crate::session::Broadcast {
            full: full.clone(),
            players: ForPlayers::Batch(public.clone()),
            request_owners: std::collections::BTreeMap::new(),
        };
        assert_eq!(
            personal_events(&public, &broadcast, Role::Player, owner),
            full
        );
        assert_eq!(
            personal_events(&public, &broadcast, Role::Player, UserId::new_v7()),
            public
        );
    }
}
