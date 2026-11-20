//! Ordered damage modifiers and absorption preserve each target resource pipeline.

use super::availability::enabled;
use super::{emit, invalid};
use crate::resources::apply_resource_change_delta;
use crate::{GameRng, GameState};
use dnd_protocol::*;

pub(super) struct DamageContext<'a> {
    pub(super) base: &'a dyn dnd_expr::Context,
    pub(super) damage: i64,
}
impl dnd_expr::Context for DamageContext<'_> {
    fn lookup(&self, path: &str) -> Result<dnd_expr::Value, dnd_expr::LookupError> {
        if path == "damage" {
            Ok(dnd_expr::Value::from(self.damage))
        } else {
            self.base.lookup(path)
        }
    }
}
fn damage_amount(
    profile: &DamageProfile,
    damage_type: Option<&str>,
    amount: i64,
    fields: &dyn dnd_expr::Context,
) -> Result<i64, RejectReason> {
    let mut amount = amount.max(0);
    for modifier in &profile.modifiers {
        if !modifier.types.is_empty()
            && !damage_type.is_some_and(|t| modifier.types.iter().any(|id| id == t))
        {
            continue;
        }
        let context = DamageContext {
            base: fields,
            damage: amount,
        };
        let applies = if modifier.condition.is_empty() {
            true
        } else {
            let value = dnd_expr::Expr::parse(&modifier.condition)
                .and_then(|e| e.eval(&context))
                .map_err(|_| invalid())?;
            value
                .as_bool()
                .unwrap_or_else(|| value.as_integer().is_ok_and(|n| n != 0))
        };
        if applies {
            amount = dnd_expr::Expr::parse(&modifier.amount)
                .and_then(|e| e.eval_integer(&context))
                .map_err(|_| invalid())?;
            if !(0..=dnd_protocol::validate::MAX_SAFE_INTEGER).contains(&amount) {
                return Err(invalid());
            }
        }
    }
    Ok(amount)
}
pub(crate) fn apply_damage(
    state: &GameState,
    character: &CharacterDto,
    action: &PluginAction,
    amount: i64,
    at_ms: i64,
    rng: &mut dyn GameRng,
) -> Result<Vec<Event>, RejectReason> {
    let profile = action
        .damage_profile
        .as_ref()
        .map(|id| {
            state
                .rules()
                .and_then(|r| r.mechanics.damage_profiles.iter().find(|p| &p.id == id))
                .ok_or_else(invalid)
        })
        .transpose()?
        .filter(|p| enabled(state, p.feature.as_deref()));
    let mut remaining = if let Some(profile) = profile {
        damage_amount(
            profile,
            action.damage_type.as_deref(),
            amount,
            &crate::modifiers::effective_fields(state, character)?,
        )?
    } else {
        amount.max(0)
    };
    let taken = remaining;
    let mut work = state.clone();
    let mut events = Vec::new();
    let resources: Vec<&str> = profile
        .into_iter()
        .flat_map(|p| p.absorb.iter().map(String::as_str))
        .chain(std::iter::once(action.resource.as_str()))
        .collect();
    for id in resources {
        if remaining == 0 {
            break;
        }
        let c = work.characters.get(&character.id).ok_or_else(invalid)?;
        let (change, delta) = apply_resource_change_delta(&work, c, id, remaining, false, rng);
        let delta = delta.ok_or_else(invalid)?;
        if delta > 0 || -delta > remaining {
            return Err(invalid());
        }
        remaining += delta;
        // Empty buffers need no event or resource-change trigger.
        if delta != 0 {
            emit(&mut work, &mut events, change);
        }
    }
    let maintained =
        crate::maintained::on_damage(&work, character.id, &action.resource, taken, at_ms, rng)?;
    events.extend(maintained);
    Ok(events)
}
