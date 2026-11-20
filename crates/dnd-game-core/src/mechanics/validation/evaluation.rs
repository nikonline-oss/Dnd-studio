//! Evaluate definitions against the original default character scope.

use super::super::damage::DamageContext;
use super::super::invalid;
use dnd_protocol::*;

pub(crate) fn check_evaluation(
    rules: &SystemRulesDto,
    base: &dyn dnd_expr::Context,
) -> Result<(), RejectReason> {
    struct Vars<'a>(&'a dyn dnd_expr::Context);
    impl dnd_expr::Context for Vars<'_> {
        fn lookup(&self, path: &str) -> Result<dnd_expr::Value, dnd_expr::LookupError> {
            match path {
                "total" | "natural" | "difficulty" => Ok(dnd_expr::Value::from(10)),
                _ => self.0.lookup(path),
            }
        }
    }
    let vars = Vars(base);
    let test = |expression: &str| -> Result<(), RejectReason> {
        if expression.is_empty() {
            return Ok(());
        }
        dnd_expr::Expr::parse(expression)
            .and_then(|e| e.eval(&vars))
            .map(|_| ())
            .map_err(|_| invalid())
    };
    let dice = |expression: &str| -> Result<(), RejectReason> {
        dnd_dice::Expr::parse(expression)
            .and_then(|e| {
                e.roll(
                    &dnd_dice::ExprFields(&vars),
                    &mut dnd_dice::SplitMix64::new(0),
                )
            })
            .map(|_| ())
            .map_err(|_| invalid())
    };
    let distance = |expression: &str| -> Result<(), RejectReason> {
        let n = dnd_expr::Expr::parse(expression)
            .and_then(|e| e.eval_integer(base))
            .map_err(|_| invalid())?;
        if !(0..=1000).contains(&n) {
            return Err(invalid());
        }
        Ok(())
    };
    for profile in &rules.mechanics.damage_profiles {
        let context = DamageContext { base, damage: 10 };
        for modifier in &profile.modifiers {
            if !modifier.condition.is_empty() {
                dnd_expr::Expr::parse(&modifier.condition)
                    .and_then(|e| e.eval(&context))
                    .map_err(|_| invalid())?;
            }
            let amount = dnd_expr::Expr::parse(&modifier.amount)
                .and_then(|e| e.eval_integer(&context))
                .map_err(|_| invalid())?;
            if !(0..=dnd_protocol::validate::MAX_SAFE_INTEGER).contains(&amount) {
                return Err(invalid());
            }
        }
    }
    for r in &rules.mechanics.interruption_rules {
        distance(&r.range_cells)?;
        test(&r.source_condition)?;
        test(&r.target_condition)?;
    }
    for a in &rules.mechanics.actions {
        if let Some(r) = &a.interrupt {
            dice(&r.save_dice)?;
            let dc = dnd_expr::Expr::parse(&r.save_dc)
                .and_then(|e| e.eval_integer(base))
                .map_err(|_| invalid())?;
            if !(0..=dnd_protocol::validate::MAX_SAFE_INTEGER).contains(&dc) {
                return Err(invalid());
            }
            test(&r.cancel_if)?;
        }
    }
    for b in &rules.mechanics.turn_budgets {
        if let Some(e) = &b.amount {
            let amount = dnd_expr::Expr::parse(e)
                .and_then(|e| e.eval_integer(base))
                .map_err(|_| invalid())?;
            let max = rules
                .resources
                .iter()
                .find(|r| r.id == b.resource)
                .ok_or_else(invalid)?;
            let max = dnd_expr::Expr::parse(&max.max)
                .and_then(|e| e.eval_integer(base))
                .map_err(|_| invalid())?;
            if !(0..=max).contains(&amount) {
                return Err(invalid());
            }
        }
    }
    crate::maintained::validate(rules, base)?;
    test(&rules.mechanics.movement_condition)?;
    for action in &rules.mechanics.actions {
        test(&action.condition)?;
        for cost in &action.costs {
            let amount = dnd_expr::Expr::parse(&cost.amount)
                .and_then(|e| e.eval_integer(base))
                .map_err(|_| invalid())?;
            if !(1..=1_000_000).contains(&amount) {
                return Err(invalid());
            }
        }
        distance(&action.range_cells)?;
        dice(&action.damage_dice)?;
        for expression in [&action.hit, &action.save_dc, &action.critical_if]
            .into_iter()
            .flatten()
        {
            test(expression)?;
        }
        for expression in [
            &action.attack_dice,
            &action.save_dice,
            &action.critical_dice,
        ]
        .into_iter()
        .flatten()
        {
            dice(expression)?;
        }
    }
    for rule in &rules.mechanics.movement_rules {
        distance(&rule.reach_cells)?;
        test(&rule.source_condition)?;
        test(&rule.target_condition)?;
    }
    Ok(())
}
