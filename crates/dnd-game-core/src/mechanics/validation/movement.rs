//! Movement formula and reaction hook definitions.

use super::super::invalid;
use super::{Checks, expr, ident};
use dnd_protocol::*;
use std::collections::BTreeSet;

pub(super) fn condition(checks: &Checks<'_>) -> Result<(), RejectReason> {
    let rules = checks.rules;
    let m = &rules.mechanics;
    if !expr(&m.movement_condition) {
        return Err(invalid());
    }
    Ok(())
}

pub(super) fn hooks(checks: &Checks<'_>) -> Result<(), RejectReason> {
    let rules = checks.rules;
    let m = &rules.mechanics;
    let mut ids = BTreeSet::new();
    for h in &m.movement_rules {
        if !ident(&h.id)
            || !ids.insert(&h.id)
            || !checks.feature(&h.feature)
            || !expr(&h.reach_cells)
            || h.reach_cells.is_empty()
            || h.movement_modes.is_empty()
            || h.movement_modes.len() > 3
            || !expr(&h.source_condition)
            || !expr(&h.target_condition)
            || !m
                .actions
                .iter()
                .any(|a| a.id == h.action && a.radius_cells.is_none() && a.interrupt.is_none())
        {
            return Err(invalid());
        }
    }
    Ok(())
}
