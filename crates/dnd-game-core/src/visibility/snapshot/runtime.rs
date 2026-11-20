//! Filter the original runtime clone for one player and visible entities.

use dnd_protocol::{PluginRuntime, UserId};

use super::super::PlayersSee;
use crate::state::GameState;
pub(super) fn for_user(state: &GameState, user: UserId) -> PluginRuntime {
    let mut runtime = state.plugin_runtime.clone();
    let see = PlayersSee::of(state);
    runtime.trigger_runs.clear();
    runtime.saves.retain_mut(|g| {
        g.targets.retain(|t| {
            see.tokens.contains(&t.token)
                && state
                    .characters
                    .get(&t.character)
                    .is_some_and(|c| c.owner == Some(user))
        });
        if g.source.is_some_and(|id| !see.tokens.contains(&id)) {
            g.source = None;
        }
        !g.targets.is_empty()
    });
    runtime.action_stacks.retain_mut(|stack| {
        stack.frames.retain_mut(|frame| {
            let own = state
                .characters
                .get(&frame.owner)
                .is_some_and(|c| c.owner == Some(user));
            frame.offers.retain(|offer| {
                see.tokens.contains(&offer.source)
                    && see.tokens.contains(&frame.source)
                    && state
                        .tokens
                        .get(&offer.source)
                        .and_then(|t| t.character_id)
                        .and_then(|id| state.characters.get(&id))
                        .is_some_and(|c| c.owner == Some(user))
            });
            // A GM may declare an owned character's action against a hidden target.
            let declared_by_user = frame.controller == Some(user);
            if !own {
                frame.controller = None;
                frame.deferred.clear();
            }
            if !own || !declared_by_user || frame.target.is_some_and(|id| !see.tokens.contains(&id))
            {
                frame.target = None;
                frame.x = 0;
                frame.y = 0;
            }
            see.tokens.contains(&frame.source) && (own || !frame.offers.is_empty())
        });
        !stack.frames.is_empty() || see.maps.contains(&stack.map)
    });
    runtime.maintained.retain_mut(|entry| {
        let own = state
            .characters
            .get(&entry.owner)
            .is_some_and(|c| c.owner == Some(user))
            && see.tokens.contains(&entry.source);
        entry.effects.retain(|id| see.effects.contains(id));
        own
    });
    runtime.movements.retain_mut(|m| {
        m.handled.clear();
        m.offers.retain(|o| {
            state
                .tokens
                .get(&o.source)
                .and_then(|t| t.character_id)
                .and_then(|id| state.characters.get(&id))
                .is_some_and(|c| c.owner == Some(user))
                && see.tokens.contains(&o.source)
                && see.tokens.contains(&m.token)
        });
        !m.offers.is_empty()
            || (see.tokens.contains(&m.token)
                && state
                    .tokens
                    .get(&m.token)
                    .and_then(|t| t.character_id)
                    .and_then(|id| state.characters.get(&id))
                    .is_some_and(|c| c.owner == Some(user)))
    });
    runtime
        .visuals
        .retain(|v| see.maps.contains(&v.map) && see.tokens.contains(&v.source));
    runtime
}
