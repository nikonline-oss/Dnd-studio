//! The matrix, checked on actual payloads rather than on a renderer's decisions.

use dnd_protocol::Role;
use serde_json::json;

use super::{AuditedField, FieldAudience, filter_sheet, visible_paths};

fn fields() -> Vec<AuditedField> {
    vec![
        AuditedField {
            bind: "hp".to_owned(),
            audience: FieldAudience::All,
        },
        AuditedField {
            bind: "background".to_owned(),
            audience: FieldAudience::Owner,
        },
        AuditedField {
            bind: "secret_notes".to_owned(),
            audience: FieldAudience::Gm,
        },
    ]
}

fn sheet() -> serde_json::Value {
    json!({
        "hp": 12,
        "background": "acolyte",
        "secret_notes": "the duke is a lich"
    })
}

#[test]
fn the_matrix_matches_the_table() {
    let expected = [
        (Role::Gm, false, vec!["hp", "background", "secret_notes"]),
        (Role::CoGm, false, vec!["hp", "background", "secret_notes"]),
        (Role::Player, true, vec!["hp", "background"]),
        (Role::Player, false, vec!["hp"]),
        (Role::Spectator, false, vec!["hp"]),
        // A spectator is never the owner, but the matrix must not widen if told otherwise.
        (Role::Spectator, true, vec!["hp"]),
    ];
    for (role, is_owner, want) in expected {
        assert_eq!(
            visible_paths(&fields(), role, is_owner),
            want,
            "{role:?} owner={is_owner}"
        );
    }
}

#[test]
fn a_hidden_field_is_absent_from_the_payload_not_null() {
    let payload = filter_sheet(&sheet(), &fields(), Role::Player, false);
    assert_eq!(payload, json!({ "hp": 12 }));
    assert!(payload.get("secret_notes").is_none());
    assert!(payload.get("background").is_none());

    let owner = filter_sheet(&sheet(), &fields(), Role::Player, true);
    assert_eq!(owner, json!({ "hp": 12, "background": "acolyte" }));

    let gm = filter_sheet(&sheet(), &fields(), Role::Gm, false);
    assert_eq!(gm["secret_notes"], json!("the duke is a lich"));
}

#[test]
fn the_secret_never_appears_in_any_serialization_of_a_non_gm_payload() {
    for role in [Role::Gm, Role::CoGm, Role::Player, Role::Spectator] {
        let payload = filter_sheet(&sheet(), &fields(), role, role == Role::Player);
        let text = serde_json::to_string(&payload).unwrap();
        assert_eq!(
            text.contains("lich"),
            role.is_game_master(),
            "{role:?} payload: {text}"
        );
    }
}

#[test]
fn a_revoked_field_disappears_on_the_next_filter() {
    let before = filter_sheet(&sheet(), &fields(), Role::Player, true);
    assert!(before.get("background").is_some());
    let after = filter_sheet(&sheet(), &fields(), Role::Player, false);
    assert!(after.get("background").is_none());
}

#[test]
fn a_path_missing_from_the_sheet_is_simply_not_produced() {
    let sparse = json!({ "hp": 3 });
    let payload = filter_sheet(&sparse, &fields(), Role::Gm, false);
    assert_eq!(payload, json!({ "hp": 3 }));
}

#[test]
fn nested_paths_keep_their_shape() {
    let fields = vec![AuditedField {
        bind: "sheet.hp".to_owned(),
        audience: FieldAudience::All,
    }];
    let source = json!({"sheet": {"hp": 9, "ac": 14}});
    assert_eq!(
        filter_sheet(&source, &fields, Role::Spectator, false),
        json!({"sheet": {"hp": 9}}),
        "only the named leaf is copied"
    );
}
