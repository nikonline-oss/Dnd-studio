//! Action declarations and their cross-references retain the existing checks.

use super::super::invalid;
use super::{Checks, dice, expr, ident};
use dnd_protocol::*;
use std::collections::BTreeSet;

pub(super) fn validate(checks: &Checks<'_>) -> Result<(), RejectReason> {
    let rules = checks.rules;
    let m = &rules.mechanics;
    let mut ids = BTreeSet::new();
    for a in &m.actions {
        if (a.save_prompt
            && (a.save_dice.is_none()
                || a.attack_dice.is_some()
                || a.maintain.is_some()
                || a.reaction_only))
            || (!a.save_failure.is_empty() && !expr(&a.save_failure))
            || a.sheet_group
                .as_ref()
                .is_some_and(|id| !m.action_groups.iter().any(|g| &g.id == id))
            || a.spatial
                .feature
                .as_deref()
                .is_some_and(|f| !checks.feature(f))
            || (a.spatial.area_line_of_effect && a.radius_cells.is_none())
            || a.timing
                .as_ref()
                .is_some_and(|t| t.feature.as_deref().is_some_and(|f| !checks.feature(f)))
            || a.interrupt.as_ref().is_some_and(|r| {
                !a.reaction_only
                    || a.target_self
                    || a.radius_cells.is_some()
                    || a.maintain.is_some()
                    || a.turn_condition.is_some()
                    || a.attack_dice.is_some()
                    || a.save_dice.is_some()
                    || a.damage_dice.trim() != "0"
                    || !dice(&r.save_dice)
                    || r.save_dc.is_empty()
                    || !expr(&r.save_dc)
                    || r.cancel_if.is_empty()
                    || !expr(&r.cancel_if)
                    || r.tags.len() > 16
                    || r.tags.iter().any(|t| !ident(t))
            })
            || a.maintain.as_ref().is_some_and(|def| {
                !m.maintained_rules.iter().any(|r| r.id == def.rule)
                    || ["en", "ru"]
                        .iter()
                        .any(|lang| a.label.get(lang).chars().count() > MAX_EFFECT_LABEL)
                    || !rules.conditions.iter().any(|c| c.id == def.condition)
                    || a.attack_dice.is_some()
                    || a.save_dice.is_some()
                    || a.damage_dice.trim() != "0"
                    || a.turn_condition.is_some()
                    || a.reaction_only
                    || match def.duration {
                        EffectDurationDef::Rounds { rounds } => {
                            !(1..=MAX_EFFECT_SPAN).contains(&rounds)
                        }
                        EffectDurationDef::Turns { turns } => {
                            !(1..=MAX_EFFECT_SPAN).contains(&turns)
                        }
                        EffectDurationDef::GameTime { seconds } => {
                            !(1..=604_800).contains(&seconds)
                        }
                        EffectDurationDef::RealTime { minutes } => {
                            !(1..=MAX_EFFECT_MINUTES).contains(&minutes)
                        }
                    }
            })
            || a.costs.len() > 16
            || (a.cost.is_some() && !a.costs.is_empty())
            || a.costs.iter().any(|c| {
                !checks.resource(&c.resource)
                    || c.feature.as_deref().is_some_and(|f| !checks.feature(f))
                    || c.amount.is_empty()
                    || !expr(&c.amount)
            })
            || a.tags.len() > 16
            || a.tags.iter().any(|t| t.is_empty() || t.len() > 64)
            || a.activation.is_some_and(|c| {
                !matches!(
                    c,
                    RuleCapability::Action | RuleCapability::BonusAction | RuleCapability::Reaction
                )
            })
            || (a.reaction_only && a.activation.is_some_and(|c| c != RuleCapability::Reaction))
            || a.turn_condition
                .as_ref()
                .is_some_and(|id| !a.target_self || !rules.conditions.iter().any(|c| c.id == *id))
        {
            return Err(invalid());
        }
        if !ident(&a.id)
            || !ids.insert(&a.id)
            || a.feature.as_deref().is_some_and(|f| !checks.feature(f))
            || !expr(&a.condition)
            || !expr(&a.range_cells)
            || a.range_cells.is_empty()
            || a.radius_cells.is_some_and(|r| r == 0 || r > 100)
            || !(1..=10).contains(&a.save_divisor)
            || a.damage_type.as_deref().is_some_and(|t| !ident(t))
            || a.damage_profile.as_ref().is_some_and(|id| {
                !m.damage_profiles
                    .iter()
                    .any(|p| &p.id == id && !p.absorb.contains(&a.resource))
            })
            || !dice(&a.damage_dice)
            || !checks.resource(&a.resource)
            || a.cost.as_deref().is_some_and(|c| !checks.resource(c))
            || a.critical_if.as_deref().is_some_and(|e| !expr(e))
            || a.critical_dice.as_deref().is_some_and(|d| !dice(d))
            || a.attack_dice.as_deref().is_some_and(|d| !dice(d))
            || a.save_dice.as_deref().is_some_and(|d| !dice(d))
            || a.hit.as_deref().is_some_and(|h| !expr(h))
            || a.save_dc.as_deref().is_some_and(|e| !expr(e))
            || (a.attack_dice.is_some() && a.save_dice.is_some())
            || (a.save_dice.is_some() && (a.save_dc.is_none() || a.hit.is_none()))
            || a.visual.duration_ms < 50
            || a.visual.duration_ms > 5000
            || a.visual.color.len() != 7
            || !a.visual.color.starts_with('#')
            || !a.visual.color[1..].bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(invalid());
        }
    }
    Ok(())
}
