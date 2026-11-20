//! Action availability, costs and effective numeric fields.

use super::invalid;
use crate::GameState;
use crate::rule_eval::expr_holds;
use dnd_protocol::*;
use std::collections::BTreeMap;

fn active(state: &GameState) -> Option<&PluginDto> {
    state
        .system_plugin
        .as_ref()
        .and_then(|id| state.plugins.get(id))
}

pub(super) fn enabled(state: &GameState, feature: Option<&str>) -> bool {
    feature.is_none_or(|id| {
        active(state)
            .and_then(|p| {
                p.system.as_ref().and_then(|r| {
                    r.features.iter().find(|f| f.id == id).map(|f| {
                        p.feature_settings
                            .get(id)
                            .copied()
                            .unwrap_or(f.default_enabled)
                    })
                })
            })
            .unwrap_or(false)
    })
}

pub(crate) fn character<'a>(
    state: &'a GameState,
    token: &TokenDto,
) -> Result<&'a CharacterDto, RejectReason> {
    token
        .character_id
        .and_then(|id| state.characters.get(&id))
        .ok_or_else(invalid)
}

pub(crate) fn resource(state: &GameState, c: &CharacterDto, id: &str) -> Option<(i64, i64)> {
    crate::sheet_values(state, &c.sheet_json)?
        .resources
        .into_iter()
        .find(|(key, _, _)| key == id)
        .map(|(_, v, m)| (v, m))
}

pub(crate) fn eligible_base(state: &GameState, source: &TokenDto, action: &PluginAction) -> bool {
    let Ok(c) = character(state, source) else {
        return false;
    };
    crate::modifiers::allowed(
        state,
        c,
        action.activation.unwrap_or(if action.reaction_only {
            RuleCapability::Reaction
        } else {
            RuleCapability::Action
        }),
    ) && crate::economy::timing_allows(state, source, c, action)
        && enabled(state, action.feature.as_deref())
        && expr_holds(state, c, &BTreeMap::new(), &action.condition)
}

pub(crate) fn eligible(state: &GameState, source: &TokenDto, action: &PluginAction) -> bool {
    eligible_base(state, source, action)
        && character(state, source).is_ok_and(|c| action_costs(state, c, action).is_ok())
}

pub(crate) fn action_costs(
    state: &GameState,
    c: &CharacterDto,
    action: &PluginAction,
) -> Result<BTreeMap<String, i64>, RejectReason> {
    let mut costs = BTreeMap::<String, i64>::new();
    if let Some(id) = &action.cost {
        costs.insert(id.clone(), 1);
    }
    for cost in action
        .costs
        .iter()
        .filter(|cost| crate::economy::cost_applies(state, c, cost))
    {
        let amount = number(state, c, &cost.amount)?;
        if !(1..=1_000_000).contains(&amount) {
            return Err(invalid());
        }
        let total = costs.entry(cost.resource.clone()).or_default();
        *total = total.checked_add(amount).ok_or_else(invalid)?;
    }
    for (id, amount) in &costs {
        if !resource(state, c, id).is_some_and(|(current, _)| {
            current - crate::interruptions::reserved(state, c.id, id) >= *amount
        }) {
            return Err(invalid());
        }
    }
    Ok(costs)
}

pub(crate) fn number(
    state: &GameState,
    c: &CharacterDto,
    expression: &str,
) -> Result<i64, RejectReason> {
    let fields = crate::modifiers::effective_fields(state, c)?;
    dnd_expr::Expr::parse(expression)
        .and_then(|e| e.eval_integer(&fields))
        .map_err(|_| invalid())
}
