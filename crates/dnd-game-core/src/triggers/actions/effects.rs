//! Construct temporary token effects from a validated trigger action and supplied clock.
use super::super::Firing;
use crate::rng::entity_id as fresh_id;
use crate::{GameRng, GameState};
use dnd_protocol::{Event, Version};

/// Puts a temporary effect on the firing token; nothing applies without a token context.
#[allow(clippy::too_many_arguments)]
pub(super) fn apply_effect(
    work: &GameState,
    label: &str,
    condition: &Option<String>,
    resource: &Option<String>,
    dice: &Option<String>,
    heal: bool,
    reveal: &[dnd_protocol::TokenField],
    duration: dnd_protocol::EffectDurationDef,
    firing: &Firing,
    ts_ms: i64,
    rng: &mut dyn GameRng,
) -> Vec<Event> {
    use dnd_protocol::{EffectDuration, EffectDurationDef};
    let Some(token) = firing.token else {
        return Vec::new();
    };
    if work.effects.values().filter(|e| e.token == token).count()
        >= dnd_protocol::MAX_EFFECTS_PER_TOKEN
    {
        return Vec::new();
    }
    let duration = match duration {
        EffectDurationDef::Rounds { rounds } => EffectDuration::Rounds { remaining: rounds },
        EffectDurationDef::Turns { turns } => EffectDuration::Turns { remaining: turns },
        EffectDurationDef::GameTime { seconds } => EffectDuration::GameTime {
            until: work
                .campaign
                .game_clock
                .seconds
                .saturating_add(i64::from(seconds)),
        },
        EffectDurationDef::RealTime { minutes } => EffectDuration::RealTime {
            until_ts: ts_ms.saturating_add(i64::from(minutes).saturating_mul(60_000)),
        },
    };
    vec![Event::TokenEffectApplied {
        effect: dnd_protocol::TokenEffectDto {
            id: dnd_protocol::EffectId(fresh_id(rng)),
            token,
            label: label.to_owned(),
            condition: condition.clone(),
            resource: resource.clone(),
            dice: dice.clone(),
            heal,
            reveal: reveal.to_vec(),
            duration,
            version: Version::INITIAL,
        },
    }]
}
