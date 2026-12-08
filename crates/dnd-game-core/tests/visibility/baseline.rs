//! Snapshot/event reference recorded on the monolith, before separating visibility modules.

use super::*;
use serde_json::Value;

fn result(before: &GameState, events: Vec<Event>) -> Value {
    let mut after = before.clone();
    evolve_all(&mut after, &events);
    let output = match filter_for_players(before, &after, &batch(events)) {
        ForPlayers::Resnapshot => json!({ "resnapshot": true }),
        ForPlayers::Batch(batch) => json!({ "batch": batch }),
    };
    json!({ "output": output, "after": players_state(&after).to_snapshot(Seq(20)) })
}

fn reference() -> Value {
    let mut initial = world();
    initial.characters.insert(
        pooled_character_id(5),
        character(
            pooled_character_id(5),
            CharacterKind::Pc,
            Some(PLAYER),
            CharacterStatus::Draft,
        ),
    );
    let mut state = with_public_schema(initial);
    for n in [0, 1, 5] {
        let request = RollRequestDto {
            id: RollRequestId(v7(0xB100 + n)),
            label: format!("Private request {n}"),
            trigger: Some(TriggerId(v7(0xB200))),
            group: None,
            character: pooled_character_id(n),
            token: None,
            dice: "1d6".into(),
            hit: None,
            resource: "hp".into(),
            damage_dice: "1".into(),
            heal: false,
            status: RollRequestStatus::Pending,
            total: None,
            delta: None,
            version: Version::INITIAL,
        };
        state.roll_requests.insert(request.id, request);
    }
    state.plugin_runtime.movements.push(PendingMovement {
        id: IntentId(v7(0xB300)),
        token: pooled_token_id(1),
        destination_x: 100,
        destination_y: 200,
        mode: MovementMode::Voluntary,
        offers: [0, 1, 4]
            .map(|n| ReactionOffer {
                ready: n == 0,
                source: pooled_token_id(n),
                rule: "private_rule".into(),
                action: "reaction".into(),
                label: Label::Text("React".into()),
            })
            .to_vec(),
        handled: vec!["gm_only".into()],
    });
    state.tokens.get_mut(&pooled_token_id(0)).unwrap().inspector = Some(TokenInspectorPolicy {
        reveal: vec![],
        conceal: vec![],
    });
    let chat = [
        message(0, ChatVisibility::All),
        message(1, ChatVisibility::Gm),
    ];
    let snapshots: std::collections::BTreeMap<_, _> = [
        ("gm", Viewer::gm()),
        ("co_gm", Viewer::co_gm()),
        ("owner", Viewer::player(PLAYER)),
        ("other", Viewer::player(OTHER_PLAYER)),
        ("spectator", Viewer::spectator(SPECTATOR)),
        ("spectator_owner", Viewer::spectator(PLAYER)),
        ("role_player", Viewer::of(Role::Player, None)),
        ("role_spectator", Viewer::of(Role::Spectator, None)),
    ]
    .into_iter()
    .map(|(name, viewer)| (name, personal_snapshot(&state, viewer, Seq(20), &chat)))
    .collect();
    let mut revealed = state.maps[&pooled_map_id(1)].clone();
    revealed.visible_to_players = true;
    let mut hidden = state.maps[&pooled_map_id(0)].clone();
    hidden.visible_to_players = false;
    let mut transferred = state.characters[&pooled_character_id(0)].clone();
    transferred.owner = Some(OTHER_PLAYER);
    let mut token = state.tokens[&pooled_token_id(0)].clone();
    token.name = "Updated token".into();
    let mut idle = state.clone();
    idle.plugin_runtime = Default::default();
    idle.roll_requests.clear();
    json!({
        "snapshots": snapshots,
        "cheap": result(&state, vec![
            Event::TokenMoved { id: pooled_token_id(0), x: 100, y: 200 },
            Event::TokenMoved { id: pooled_token_id(4), x: 300, y: 400 },
            Event::ChatMessagePosted { message: chat[0].clone() },
            Event::ChatMessagePosted { message: chat[1].clone() },
        ]),
        "reveal": result(&state, vec![Event::MapUpdated { map: revealed }]),
        "hide": result(&state, vec![Event::MapUpdated { map: hidden }]),
        "owner_change": result(&state, vec![Event::CharacterUpdated { character: transferred }]),
        "public_payload": result(&idle, vec![Event::TokenUpdated { token }]),
        "delete": result(&state, vec![Event::TokenDeleted { id: pooled_token_id(4) }, Event::TokenDeleted { id: pooled_token_id(0) }]),
        "system_change": result(&state, vec![Event::SystemPluginSet { id: None }]),
    })
}

#[test]
fn recorded_recipient_snapshots_and_event_transitions_are_preserved() {
    let actual = reference();
    let expected: Value = serde_json::from_str(include_str!("baseline.json.snap")).unwrap();
    assert_eq!(actual, expected);
}
