//! Damage profile, ordered modifier and absorption definitions.

use super::super::invalid;
use super::{Checks, expr, ident};
use dnd_protocol::*;
use std::collections::BTreeSet;

pub(super) fn profiles(checks: &Checks<'_>) -> Result<(), RejectReason> {
    let rules = checks.rules;
    let m = &rules.mechanics;
    let mut profile_ids = BTreeSet::new();
    if m.damage_profiles.len() > 32 {
        return Err(invalid());
    }
    for profile in &m.damage_profiles {
        let mut modifiers = BTreeSet::new();
        let mut buffers = BTreeSet::new();
        if !ident(&profile.id)
            || !profile_ids.insert(&profile.id)
            || profile
                .feature
                .as_deref()
                .is_some_and(|f| !checks.feature(f))
            || profile.label.get("en").is_empty()
            || ["en", "ru"]
                .iter()
                .any(|lang| profile.label.get(lang).len() > 200)
            || profile.modifiers.len() > 64
            || profile.absorb.len() > 8
            || profile
                .absorb
                .iter()
                .any(|id| !checks.resource(id) || !buffers.insert(id))
            || profile.modifiers.iter().any(|a| {
                !ident(&a.id)
                    || !modifiers.insert(&a.id)
                    || a.types.len() > 32
                    || a.types.iter().any(|t| !ident(t))
                    || !expr(&a.condition)
                    || a.amount.is_empty()
                    || !expr(&a.amount)
            })
        {
            return Err(invalid());
        }
    }
    Ok(())
}
