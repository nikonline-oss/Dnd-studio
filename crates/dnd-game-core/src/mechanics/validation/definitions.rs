//! Structural limits, item/action groups, life formulas and GM panel references.

use super::super::invalid;
use super::{Checks, ident};
use dnd_protocol::*;
use std::collections::BTreeSet;

pub(super) fn shape(rules: &SystemRulesDto) -> Result<(), RejectReason> {
    let m = &rules.mechanics;
    if m.calendar
        .as_ref()
        .is_some_and(|c| !crate::calendar::valid(c))
        || m.item_types.len() > 32
        || m.action_groups.len() > 32
    {
        return Err(invalid());
    }
    let mut new_ids = BTreeSet::new();
    for item in &m.item_types {
        if item.id.is_empty()
            || item.id.len() > 64
            || !new_ids.insert(&item.id)
            || dnd_protocol::sheet_schema::check_schema(&item.sheet_schema).is_err()
            || !item.sheet_layout.is_object()
        {
            return Err(invalid());
        }
    }
    new_ids.clear();
    for group in &m.action_groups {
        if group.id.is_empty() || !new_ids.insert(&group.id) {
            return Err(invalid());
        }
    }
    for formula in [&m.life.dead, &m.life.npc_dead, &m.life.unconscious] {
        if !formula.is_empty() && dnd_expr::Expr::parse(formula).is_err() {
            return Err(invalid());
        }
    }

    if m.actions.len() > 128 || m.movement_rules.len() > 128 || m.turn_resources.len() > 32 {
        return Err(invalid());
    }
    Ok(())
}

pub(super) fn panel(checks: &Checks<'_>) -> Result<(), RejectReason> {
    let rules = checks.rules;
    let m = &rules.mechanics;
    let mut section_ids = BTreeSet::new();
    if m.gm_panel.len() > 24 {
        return Err(invalid());
    }
    for section in &m.gm_panel {
        if !ident(&section.id)
            || !section_ids.insert(&section.id)
            || section.label.get("en").is_empty()
            || ["ru", "en"].iter().any(|lang| {
                section.label.get(lang).len() > 200 || section.description.get(lang).len() > 2000
            })
            || section.items.len() > 128
            || section.items.iter().any(|id| match section.kind {
                GmPanelKind::Clock => !id.parse::<u32>().is_ok_and(|n| (1..=604_800).contains(&n)),
                GmPanelKind::Rules => !checks.feature(id),
                GmPanelKind::Actions => !m.actions.iter().any(|a| &a.id == id && !a.reaction_only),
                _ => true,
            })
        {
            return Err(invalid());
        }
    }
    if m.turn_resources.iter().any(|id| !checks.resource(id)) {
        return Err(invalid());
    }
    Ok(())
}
