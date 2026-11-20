//! Action entry points, phases and shared immutable execution context.

use super::invalid;
use crate::visibility::PlayersSee;
use crate::{Actor, GameRng, GameState};
use dnd_protocol::*;

mod body;
mod finish;
mod targets;
mod variables;

pub(crate) use body::execute_body;

/// References retain the exact pre-action state, character and visibility snapshots.
struct ExecutionContext<'a> {
    state: &'a GameState,
    source: &'a TokenDto,
    source_char: &'a CharacterDto,
    damage: &'a dnd_dice::Roll,
    visible: &'a PlayersSee,
    source_id: TokenId,
    cell: f64,
    at_ms: i64,
}

struct Completion {
    maintained_targets: Vec<TokenId>,
    condition_turn: Option<(CombatId, CombatantId, i64)>,
    x: i64,
    y: i64,
}

#[allow(clippy::too_many_arguments)] // Shared by player actions, reactions and trigger steps.
pub(crate) fn execute(
    state: &GameState,
    source_id: TokenId,
    action_id: &str,
    target_id: Option<TokenId>,
    x: i64,
    y: i64,
    actor: &Actor,
    at_ms: i64,
    rng: &mut dyn GameRng,
) -> Result<Vec<Event>, RejectReason> {
    if crate::sheet_actions::resolve(state, source_id, action_id)
        .is_some_and(|a| a.interrupt.is_some())
    {
        return Err(invalid());
    }
    if crate::interruptions::busy(state, source_id) {
        return Err(RejectReason::invalid("pending_action"));
    }
    if let Some(events) = crate::interruptions::begin(
        state, source_id, action_id, target_id, x, y, actor, at_ms, rng,
    )? {
        return Ok(events);
    }
    execute_body(
        state,
        source_id,
        action_id,
        target_id,
        x,
        y,
        actor,
        at_ms,
        rng,
        ExecutionPhase::Full,
    )
}

pub(crate) enum ExecutionPhase {
    Full,
    Prepare,
    Resume(Vec<DeferredCost>, IntentId, Option<Box<PluginAction>>),
}
