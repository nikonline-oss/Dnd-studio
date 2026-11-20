//! Trigger pipeline (ADR-0024): data-defined reactions joining the intent's event batch.
//! Definitions, matching, execution and scene actions have separate internal modules.
//! Events produced by a trigger do not recursively fire other triggers.

mod actions;
mod bindings;
mod continuations;
mod definitions;
mod matching;
mod runtime;
mod scope;
mod targets;
mod validation;

pub(crate) use bindings::sync_board_bindings;
pub(crate) use continuations::resume;
pub(crate) use definitions::apply;
pub(crate) use matching::react;

use crate::GameState;
use dnd_protocol::{CharacterId, MapId, PendingTriggerRun, TokenId};
use std::collections::BTreeMap;

/// Stable execution context shared by every trigger step and saved continuation.
struct Firing {
    map_id: Option<MapId>,
    character: Option<CharacterId>,
    token: Option<TokenId>,
    total: Option<i64>,
}

impl Firing {
    fn from_pending(run: &PendingTriggerRun, vars: &BTreeMap<String, i64>) -> Self {
        Self {
            map_id: run.map,
            character: run.character,
            token: run.token,
            total: vars.get("total").copied(),
        }
    }
}

/// Trigger variables include the initiating roll, without replacing a step's explicit value.
fn condition_holds(
    state: &GameState,
    condition: Option<&str>,
    firing: &Firing,
    vars: &BTreeMap<String, i64>,
) -> bool {
    let Some(condition) = condition.filter(|c| !c.trim().is_empty()) else {
        return true;
    };
    let mut all = vars.clone();
    if let Some(total) = firing.total {
        all.entry("total".to_owned()).or_insert(total);
    }
    let character = firing.character.and_then(|id| state.characters.get(&id));
    crate::rule_eval::predicate(state, character, &all, condition)
}
