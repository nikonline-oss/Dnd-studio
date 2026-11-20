//! Character resource mutations shared by actions, roll requests, turn economy and effects.
//! Resource paths come from the active system plugin; changes are bounded and announced.
use crate::characters::updated_from_rules as updated_character;
use crate::plugins::sheet_values;
use crate::rule_eval::roll_dice;
use crate::{GameRng, GameState};
use dnd_protocol::{CharacterDto, Event, SystemMessage};
use serde_json::Value;
use std::collections::BTreeMap;

/// Damage or healing of `character`'s `resource` by a dice roll, kept within 0..=max, with the
/// change announced in chat. Shared by the trigger action and the effects' recurring ticks.
pub(crate) fn change_resource(
    work: &GameState,
    character: &CharacterDto,
    resource: &str,
    dice: &str,
    heal: bool,
    vars: &BTreeMap<String, i64>,
    rng: &mut dyn GameRng,
) -> Vec<Event> {
    let Some(amount) =
        roll_dice(work, dice, Some(character), vars, rng).map(|roll| roll.total.max(0))
    else {
        return Vec::new();
    };
    apply_resource_change(work, character, resource, amount, heal, rng)
}

/// One resource change of a known amount applied to one character, announced in chat.
pub(crate) fn apply_resource_change(
    work: &GameState,
    character: &CharacterDto,
    resource: &str,
    amount: i64,
    heal: bool,
    rng: &mut dyn GameRng,
) -> Vec<Event> {
    apply_resource_change_delta(work, character, resource, amount, heal, rng).0
}

/// Like [`apply_resource_change`], also returning the applied delta (for roll requests).
pub(crate) fn apply_resource_change_delta(
    work: &GameState,
    character: &CharacterDto,
    resource: &str,
    amount: i64,
    heal: bool,
    rng: &mut dyn GameRng,
) -> (Vec<Event>, Option<i64>) {
    let applied = (|| {
        let path = resource_path(work, resource)?;
        let (_, current, max) = sheet_values(work, &character.sheet_json)?
            .resources
            .into_iter()
            .find(|(id, _, _)| id == resource)?;
        let next = if heal {
            current.saturating_add(amount).min(max.max(0))
        } else {
            current.saturating_sub(amount).max(0)
        };
        let sheet = set_integer(&character.sheet_json, &path, next)?;
        let updated = updated_character(work, character, |c| c.sheet_json = sheet)?;
        Some((
            vec![
                updated,
                crate::chat::system_for_character(
                    character.id,
                    SystemMessage::ResourceChanged {
                        name: character.name.clone(),
                        resource: resource.to_owned(),
                        delta: next - current,
                    },
                    rng,
                ),
            ],
            next - current,
        ))
    })();
    match applied {
        Some((events, delta)) => (events, Some(delta)),
        None => (Vec::new(), None),
    }
}

/// The sheet path a resource's value reads (`@hp.current` → `hp.current`), if it is a plain
/// field; computed resources cannot be changed.
pub(crate) fn resource_path(state: &GameState, resource: &str) -> Option<String> {
    let def = state.rules()?.resources.iter().find(|r| r.id == resource)?;
    let path = def.value.trim().strip_prefix('@')?;
    let plain = !path.is_empty()
        && path
            .split('.')
            .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'));
    plain.then(|| path.to_owned())
}

fn set_integer(sheet_json: &str, path: &str, value: i64) -> Option<String> {
    let mut sheet: Value = serde_json::from_str(sheet_json).ok()?;
    let mut node = &mut sheet;
    for segment in path.split('.') {
        node = node
            .as_object_mut()?
            .entry(segment)
            .or_insert_with(|| Value::Object(serde_json::Map::new()));
    }
    *node = Value::from(value);
    serde_json::to_string(&sheet).ok()
}
