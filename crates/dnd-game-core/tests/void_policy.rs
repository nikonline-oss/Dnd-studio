//! EV-2.5: the written permission matrix must equal the executed policy.
//!
//! The fixture is the specification reviewers read; this test is what keeps the code honest. Every
//! row is evaluated exactly as written, so a change to the rule either updates the table or fails.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use dnd_game_core::void_policy::{SceneBoundary, VoidDecision, VoidRequest, evaluate};
use dnd_protocol::{Role, Seq};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Row {
    name: String,
    target: i64,
    last_scene_end: Option<i64>,
    retroactive: bool,
    role: String,
    target_exists: bool,
    has_dependents: bool,
    expected: String,
}

fn rows() -> Vec<Row> {
    let bytes = std::fs::read(format!(
        "{}/tests/fixtures/void/decision_table.json",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

fn role(name: &str) -> Role {
    match name {
        "gm" => Role::Gm,
        "co_gm" => Role::CoGm,
        "player" => Role::Player,
        "spectator" => Role::Spectator,
        other => panic!("unknown role in fixture: {other}"),
    }
}

#[test]
fn every_row_of_the_permission_matrix_holds() {
    for row in rows() {
        let boundary = match row.last_scene_end {
            Some(seq) => SceneBoundary::at(Seq(seq)),
            None => SceneBoundary::none(),
        };
        let request = VoidRequest {
            role: role(&row.role),
            target: Seq(row.target),
            retroactive: row.retroactive,
            has_dependents: row.has_dependents,
            target_exists: row.target_exists,
        };
        let decision = evaluate(request, boundary);
        let actual = match decision {
            VoidDecision::Allowed => "allowed".to_owned(),
            VoidDecision::Refused(reason) => reason.code().to_owned(),
        };
        assert_eq!(actual, row.expected, "row `{}`", row.name);
        // The same question always gets the same answer.
        assert_eq!(evaluate(request, boundary), decision, "row `{}`", row.name);
    }
}

#[test]
fn the_matrix_covers_every_role_and_the_unmarked_campaign() {
    let rows = rows();
    for role in ["gm", "co_gm", "player", "spectator"] {
        assert!(rows.iter().any(|row| row.role == role), "role {role}");
    }
    assert!(
        rows.iter().any(|row| row.last_scene_end.is_none()),
        "a campaign without scene markers must be covered"
    );
    assert!(
        !rows.iter().any(|row| row.expected.is_empty()),
        "every row states an expected outcome"
    );
}
