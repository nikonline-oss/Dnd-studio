//! Evaluate plugin rule predicates and dice in an explicit, read-only character scope.
//! Context construction stays separate from truth conversion so actor/target contexts can
//! reuse evaluation without adopting a character scope or changing their empty-string policy.
use crate::chat::DiceRngAdapter;
use crate::plugins::CharacterFields;
use crate::{GameRng, GameState};
use dnd_expr::{Context, Expr, LookupError, Value as ExprValue};
use dnd_protocol::CharacterDto;
use std::collections::{BTreeMap, BTreeSet};

/// A parsed expression must yield a bool or integer; errors are false. Empty policy is the caller's.
pub(crate) fn expression_holds(context: &dyn Context, expression: &str) -> bool {
    Expr::parse(expression)
        .and_then(|e| e.eval(context))
        .is_ok_and(|value| {
            value
                .as_bool()
                .unwrap_or_else(|| value.as_integer().is_ok_and(|n| n != 0))
        })
}

/// Predicates over an optional character plus explicit variables. Blank means no restriction.
pub(crate) fn predicate(
    state: &GameState,
    character: Option<&CharacterDto>,
    vars: &BTreeMap<String, i64>,
    expression: &str,
) -> bool {
    expression.trim().is_empty()
        || expression_holds(&Scope::new(state, character, vars), expression)
}

/// Convenience for per-character action, save and reaction checks.
pub(crate) fn expr_holds(
    state: &GameState,
    character: &CharacterDto,
    vars: &BTreeMap<String, i64>,
    expression: &str,
) -> bool {
    predicate(state, Some(character), vars, expression)
}

/// Rule variables, known conditions and effective character fields for expressions/dice.
struct Scope<'a> {
    conditions: BTreeSet<String>,
    known_conditions: BTreeSet<String>,
    fields: Option<CharacterFields>,
    vars: &'a BTreeMap<String, i64>,
}

impl<'a> Scope<'a> {
    fn new(
        state: &GameState,
        character: Option<&CharacterDto>,
        vars: &'a BTreeMap<String, i64>,
    ) -> Self {
        Self {
            conditions: character
                .map(|c| crate::modifiers::active_conditions(state, c))
                .unwrap_or_default(),
            known_conditions: state
                .rules()
                .map(|r| r.conditions.iter().map(|c| c.id.clone()).collect())
                .unwrap_or_default(),
            fields: character.and_then(|c| crate::modifiers::effective_fields(state, c).ok()),
            vars,
        }
    }
}

impl Context for Scope<'_> {
    fn lookup(&self, path: &str) -> Result<ExprValue, LookupError> {
        if let Some(id) = path.strip_prefix("condition.") {
            return if self.known_conditions.contains(id) {
                Ok(ExprValue::Bool(self.conditions.contains(id)))
            } else {
                Err(LookupError::Unknown)
            };
        }
        if let Some(value) = self.vars.get(path) {
            return Ok(ExprValue::from(*value));
        }
        match &self.fields {
            Some(fields) => Context::lookup(fields, path),
            None => Err(LookupError::Unknown),
        }
    }
}

impl dnd_dice::FieldLookup for Scope<'_> {
    fn lookup(&self, path: &str) -> Result<i64, dnd_dice::LookupError> {
        if let Some(value) = self.vars.get(path) {
            return Ok(*value);
        }
        match &self.fields {
            Some(fields) => dnd_dice::FieldLookup::lookup(fields, path),
            None => Err(dnd_dice::LookupError::Unknown),
        }
    }
}

pub(crate) fn roll_dice(
    state: &GameState,
    dice: &str,
    character: Option<&CharacterDto>,
    vars: &BTreeMap<String, i64>,
    rng: &mut dyn GameRng,
) -> Option<dnd_dice::Roll> {
    let scope = Scope::new(state, character, vars);
    dnd_dice::Expr::parse(dice)
        .ok()?
        .roll(&scope, &mut DiceRngAdapter(rng))
        .ok()
}

#[cfg(test)]
mod tests;
