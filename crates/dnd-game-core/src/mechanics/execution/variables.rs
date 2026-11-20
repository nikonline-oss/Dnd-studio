//! Identical attack/save roll variables; absent natural leaves prior variables intact.

use std::collections::BTreeMap;

pub(super) fn record(vars: &mut BTreeMap<String, i64>, roll: &dnd_dice::Roll) {
    vars.insert("total".into(), roll.total);
    if let Some(natural) = roll.terms.iter().find_map(|t| match &t.term {
        dnd_dice::TermDetail::Dice { dice, .. } => {
            dice.iter().find(|d| d.kept).map(|d| i64::from(d.value))
        }
        _ => None,
    }) {
        vars.insert("natural".into(), natural);
    }
}
