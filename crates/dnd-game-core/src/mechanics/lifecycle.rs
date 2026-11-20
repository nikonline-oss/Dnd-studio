//! Cancel pending movement after invalidating configuration or entity changes.

use super::runtime_event;
use crate::{GameRng, GameState, evolve};
use dnd_protocol::*;

/// Rule or entity changes discard suspended movements that can no longer be continued.
pub(crate) fn after(state: &GameState, events: &[Event], _rng: &mut dyn GameRng) -> Vec<Event> {
    let mut work = state.clone();
    for e in events {
        evolve(&mut work, e);
    }
    let mut result = Vec::new();
    // Configuration/deletion cancels suspended work, leaving the token at its last committed position.
    if events.iter().any(|e| {
        matches!(
            e,
            Event::MapDeleted { .. }
                | Event::SystemPluginSet { .. }
                | Event::PluginInstalled { .. }
                | Event::PluginUninstalled { .. }
                | Event::TokenDeleted { .. }
                | Event::CharacterDeleted { .. }
                | Event::CombatEnded { .. }
        )
    }) && !work.plugin_runtime.movements.is_empty()
    {
        work.plugin_runtime.movements.clear();
        result.push(runtime_event(&work));
    }
    result
}
