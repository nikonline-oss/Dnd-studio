//! Interruption, turn-budget and maintained-effect policy definitions.

use super::super::invalid;
use super::{Checks, dice, expr, ident};
use dnd_protocol::*;
use std::collections::BTreeSet;

pub(super) fn interruptions(checks: &Checks<'_>) -> Result<(), RejectReason> {
    let rules = checks.rules;
    let m = &rules.mechanics;
    let mut interruption_ids = BTreeSet::new();
    if m.interruption_rules.len() > 128 {
        return Err(invalid());
    }
    for r in &m.interruption_rules {
        if !ident(&r.id)
            || !interruption_ids.insert(&r.id)
            || r.feature.as_deref().is_some_and(|id| !checks.feature(id))
            || !m
                .actions
                .iter()
                .any(|a| a.id == r.action && a.reaction_only && a.interrupt.is_some())
            || r.tags.len() > 16
            || r.any_tags.len() > 16
            || r.tags.iter().chain(&r.any_tags).any(|t| !ident(t))
            || r.range_cells.is_empty()
            || !expr(&r.range_cells)
            || !expr(&r.source_condition)
            || !expr(&r.target_condition)
        {
            return Err(invalid());
        }
    }
    Ok(())
}

pub(super) fn budgets(checks: &Checks<'_>) -> Result<(), RejectReason> {
    let rules = checks.rules;
    let m = &rules.mechanics;
    let mut budget_ids = BTreeSet::new();
    if m.turn_budgets.len() > 32 {
        return Err(invalid());
    }
    for b in &m.turn_budgets {
        if !checks.resource(&b.resource)
            || !crate::economy::writable_budget(rules, &b.resource)
            || !budget_ids.insert(&b.resource)
            || b.feature.as_deref().is_some_and(|f| !checks.feature(f))
            || b.label.get("en").is_empty()
            || ["en", "ru"]
                .iter()
                .any(|lang| b.label.get(lang).len() > 200)
            || b.amount.as_ref().is_some_and(|s| s.is_empty() || !expr(s))
            || !rules
                .resources
                .iter()
                .find(|r| r.id == b.resource)
                .is_some_and(|r| {
                    r.value.trim().strip_prefix('@').is_some_and(|p| {
                        !p.is_empty()
                            && p.bytes()
                                .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'.')
                    })
                })
        {
            return Err(invalid());
        }
    }
    Ok(())
}

pub(super) fn maintained(checks: &Checks<'_>) -> Result<(), RejectReason> {
    let rules = checks.rules;
    let m = &rules.mechanics;
    let mut policy_ids = BTreeSet::new();
    if m.maintained_rules.len() > 32 {
        return Err(invalid());
    }
    for policy in &m.maintained_rules {
        if !ident(&policy.id)
            || !policy_ids.insert(&policy.id)
            || !ident(&policy.exclusive_group)
            || policy.label.get("en").is_empty()
            || ["en", "ru"]
                .iter()
                .any(|lang| policy.label.get(lang).len() > 200)
            || policy
                .feature
                .as_deref()
                .is_some_and(|id| !checks.feature(id))
            || !expr(&policy.keep_condition)
            || !checks.resource(&policy.damage_check.resource)
            || !dice(&policy.damage_check.dice)
            || policy.damage_check.difficulty.is_empty()
            || !expr(&policy.damage_check.difficulty)
            || policy.damage_check.success.is_empty()
            || !expr(&policy.damage_check.success)
            || policy.damage_check.tags.len() > 16
            || policy.damage_check.tags.iter().any(|t| !ident(t))
        {
            return Err(invalid());
        }
    }
    Ok(())
}
