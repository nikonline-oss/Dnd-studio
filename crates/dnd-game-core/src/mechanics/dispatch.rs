//! Intent routing preserves the existing mechanics pipeline.

use super::movement::{movement, resolve};
use super::{execute, invalid, runtime_event};
use crate::{Actor, GameRng, GameState};
use dnd_protocol::*;

pub(crate) fn apply(
    state: &GameState,
    envelope: &IntentEnvelope,
    actor: &Actor,
    rng: &mut dyn GameRng,
) -> Option<Result<Vec<Event>, RejectReason>> {
    let result = match &envelope.intent {
        Intent::ResolveActionSave { group, target } => {
            crate::saves::resolve(state, *group, *target, envelope.ts_ms, rng)
        }
        Intent::CancelActionSaves { group } => crate::saves::cancel(state, *group, rng),
        Intent::MoveToken { id, x, y } => movement(
            state,
            *id,
            *x,
            *y,
            MovementMode::Voluntary,
            envelope.intent_id,
            Vec::new(),
        ),
        Intent::MoveTokenWithMode { id, x, y, mode } => {
            movement(state, *id, *x, *y, *mode, envelope.intent_id, Vec::new())
        }
        Intent::ResolvePluginReaction {
            movement,
            source,
            accept,
        } => resolve(
            state,
            *movement,
            *source,
            *accept,
            actor,
            envelope.ts_ms,
            rng,
        ),
        Intent::ResolveActionReaction {
            stack,
            frame,
            source,
            accept,
        } => crate::interruptions::answer(
            state,
            *stack,
            *frame,
            *source,
            *accept,
            actor,
            envelope.ts_ms,
            rng,
        ),
        Intent::ContinuePluginAction { stack, frame } => {
            crate::interruptions::continue_action(state, *stack, *frame, envelope.ts_ms, rng)
        }
        Intent::CancelActionStack { stack } => crate::interruptions::cancel(
            state,
            *stack,
            ActionResolution::Cancelled,
            envelope.ts_ms,
            rng,
        ),
        Intent::EndMaintainedEffect { id } => crate::maintained::end(state, *id),
        Intent::CancelPluginMovement { movement } => {
            let mut work = state.clone();
            if !work
                .plugin_runtime
                .movements
                .iter()
                .any(|m| m.id == *movement)
            {
                return Some(Err(RejectReason::NotFound));
            }
            work.plugin_runtime.movements.retain(|m| m.id != *movement);
            Ok(vec![runtime_event(&work)])
        }
        Intent::ExecutePluginAction {
            source,
            action,
            target,
            x,
            y,
        } => {
            if state
                .tokens
                .get(source)
                .is_some_and(|t| crate::rules_view::map_busy(state, t.map_id))
            {
                return Some(Err(invalid()));
            }

            if state
                .plugin_runtime
                .movements
                .iter()
                .any(|m| m.token == *source || m.offers.iter().any(|o| o.source == *source))
            {
                return Some(Err(invalid()));
            }
            if crate::sheet_actions::resolve(state, *source, action)
                .is_some_and(|a| a.reaction_only)
            {
                return Some(Err(invalid()));
            }
            execute(
                state,
                *source,
                action,
                *target,
                *x,
                *y,
                actor,
                envelope.ts_ms,
                rng,
            )
        }
        _ => return None,
    };
    Some(result)
}
