//! Map scope and once-only eligibility shared by definition, matching, runtime and bindings.
use crate::GameState;
use dnd_protocol::{MapId, TriggerDef, TriggerDto, TriggerEvent};

/// Resolve old zone definitions without mutating snapshots or replayed events.
pub(super) fn effective_maps(state: &GameState, def: &TriggerDef) -> Vec<MapId> {
    if !def.map_ids.is_empty() {
        return def.map_ids.clone();
    }
    let zone = match def.event {
        TriggerEvent::RollInZone { zone, .. } | TriggerEvent::TokenEnteredZone { zone } => {
            Some(zone)
        }
        _ => None,
    };
    zone.and_then(|id| state.zones.get(&id))
        .map(|z| vec![z.map_id])
        .unwrap_or_default()
}

pub(super) fn available(trigger: &TriggerDto, map_id: Option<MapId>) -> bool {
    // A legacy spent record has no map list: preserve its spent state until explicitly edited.
    if trigger.fired && trigger.fired_maps.is_empty() {
        return false;
    }
    map_id.map_or(!trigger.fired, |id| !trigger.fired_maps.contains(&id))
}
