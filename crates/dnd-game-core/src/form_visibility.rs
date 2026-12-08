//! Authoritative visibility for authoring form fields (EV-4.3a).
//!
//! The authoring format lets an author mark a field `all`, `gm` or `owner`. That marking must
//! decide what is **in the payload**, not what the UI chooses to draw: a renderer that hides a key
//! has already handed the secret to the client. This module is the single place the decision is
//! made, so both the local view and the session payload can use it.
//!
//! Matrix (ADR-0049 extended to authoring audiences):
//!
//! | audience | gm | co_gm | owner | other player | spectator |
//! | -------- | -- | ----- | ----- | ------------ | --------- |
//! | `all`    | ✓  | ✓     | ✓     | ✓            | ✓         |
//! | `owner`  | ✓  | ✓     | ✓     | —            | —         |
//! | `gm`     | ✓  | ✓     | —     | —            | —         |

use dnd_protocol::Role;

/// Who a field is written for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldAudience {
    /// Everyone at the table, including spectators.
    All,
    /// The owner of the character and the game masters.
    Owner,
    /// Game masters only.
    Gm,
}

impl FieldAudience {
    /// Whether `role` (who `is_owner` describes) may see a field of this audience.
    ///
    /// `is_owner` is a relationship, not a role: a GM who also owns the character sees it as
    /// owner, which is already covered by the GM rule and cannot widen anything.
    #[must_use]
    pub fn visible_to(self, role: Role, is_owner: bool) -> bool {
        match self {
            Self::All => true,
            Self::Owner => role.is_game_master() || (is_owner && role == Role::Player),
            Self::Gm => role.is_game_master(),
        }
    }

    // The mapping from an authoring document's `visibility` to this enum belongs to the layer
    // that knows both formats (`dnd-plugin` owns the authoring type, this crate must not depend on
    // it), so it is not offered here.
}

/// A field with its audience, in the order the author wrote it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditedField {
    /// Dotted path into the sheet data.
    pub bind: String,
    /// Who may see it.
    pub audience: FieldAudience,
}

/// Keeps only the paths `role` may see, in the author's order.
///
/// Used to build the payload: a hidden path is never copied, so no renderer can leak it.
#[must_use]
pub fn visible_paths(fields: &[AuditedField], role: Role, is_owner: bool) -> Vec<&str> {
    fields
        .iter()
        .filter(|field| field.audience.visible_to(role, is_owner))
        .map(|field| field.bind.as_str())
        .collect()
}

/// Filters a sheet document down to the fields `role` may receive.
///
/// A path that is hidden is **removed**, never replaced by null or an empty string: the absence
/// is the guarantee. A path that does not exist in `sheet` is simply not produced.
#[must_use]
pub fn filter_sheet(
    sheet: &serde_json::Value,
    fields: &[AuditedField],
    role: Role,
    is_owner: bool,
) -> serde_json::Value {
    let mut out = serde_json::Map::new();
    for field in fields {
        if !field.audience.visible_to(role, is_owner) {
            continue;
        }
        if let Some(value) = lookup(sheet, &field.bind) {
            insert(&mut out, &field.bind, value.clone());
        }
    }
    serde_json::Value::Object(out)
}

fn lookup<'a>(value: &'a serde_json::Value, path: &str) -> Option<&'a serde_json::Value> {
    let mut cursor = value;
    for segment in path.split('.') {
        cursor = cursor.as_object()?.get(segment)?;
    }
    Some(cursor)
}

fn insert(
    root: &mut serde_json::Map<String, serde_json::Value>,
    path: &str,
    value: serde_json::Value,
) {
    let segments: Vec<&str> = path.split('.').collect();
    let Some((last, parents)) = segments.split_last() else {
        return;
    };
    let mut cursor = root;
    for segment in parents {
        let entry = cursor
            .entry((*segment).to_owned())
            .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
        if !entry.is_object() {
            // A path that disagrees with the document's shape is skipped rather than overwriting
            // a value the author meant to keep.
            return;
        }
        cursor = match entry {
            serde_json::Value::Object(map) => map,
            _ => return,
        };
    }
    cursor.insert((*last).to_owned(), value);
}

#[cfg(test)]
mod tests;
