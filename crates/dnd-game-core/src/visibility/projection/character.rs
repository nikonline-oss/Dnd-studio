//! Public sheets and local JSON-path overrides retain their original order.

use dnd_protocol::CharacterDto;

use crate::state::GameState;

/// The character as players and spectators receive it (ADR-0049): the owner and GM roles get the
/// full sheet, everyone else only the fields the system marks as public, with the GM's overrides
/// on top (ADR-0063). A hidden name travels empty; the client shows a placeholder.
#[must_use]
pub fn public_character(state: &GameState, character: &CharacterDto) -> CharacterDto {
    CharacterDto {
        name: if state.campaign.visibility.name_public() {
            character.name.clone()
        } else {
            String::new()
        },
        sheet_json: public_sheet(state, &character.sheet_json),
        ..character.clone()
    }
}

fn public_sheet(state: &GameState, sheet: &str) -> String {
    let Some(schema) = state.rules().map(|rules| &rules.sheet_schema) else {
        return "{}".to_owned();
    };
    let Ok(data) = serde_json::from_str::<serde_json::Value>(sheet) else {
        return "{}".to_owned();
    };
    let mut public = dnd_protocol::sheet_schema::public_data(schema, &data);
    // The GM's overrides come last, on the data itself: a rule may open a field the schema hides,
    // close a field it opens, and a deeper rule wins over a shallower one (ADR-0063).
    for rule in &state.campaign.visibility.sheet {
        let segments: Vec<&str> = rule.path.split('.').collect();
        if rule.visible {
            if let Some(value) = get_path(&data, &segments) {
                set_path(&mut public, &segments, value.clone());
            }
        } else {
            remove_path(&mut public, &segments);
        }
    }
    public.to_string()
}

fn get_path<'a>(value: &'a serde_json::Value, segments: &[&str]) -> Option<&'a serde_json::Value> {
    let mut node = value;
    for segment in segments {
        node = node.get(*segment)?;
    }
    Some(node)
}

fn set_path(target: &mut serde_json::Value, segments: &[&str], value: serde_json::Value) {
    let Some((first, rest)) = segments.split_first() else {
        *target = value;
        return;
    };
    if !target.is_object() {
        *target = serde_json::Value::Object(serde_json::Map::new());
    }
    let Some(object) = target.as_object_mut() else {
        return;
    };
    let child = object
        .entry((*first).to_owned())
        .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
    set_path(child, rest, value);
}

fn remove_path(target: &mut serde_json::Value, segments: &[&str]) {
    let Some((first, rest)) = segments.split_first() else {
        return;
    };
    if let Some(object) = target.as_object_mut() {
        if rest.is_empty() {
            object.remove(*first);
        } else if let Some(child) = object.get_mut(*first) {
            remove_path(child, rest);
        }
    }
}
