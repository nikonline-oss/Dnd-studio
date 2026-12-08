//! Audited dice-draw facts: shape, cursor and per-draw bounds.
//!
//! This module proves that a reported draw is well formed and reproducible as a byte range. It
//! does not re-run the roll or prove that the host produced it; full verification stays at
//! `Host::invoke`, where the entropy pad is known.

use super::model::*;
use super::validation::value_size;

/// Checks one fact's draws: an independent cursor from zero, aligned byte ranges inside the pad,
/// and a bounded full serialization per draw.
pub fn validate_dice_draws(draws: &[PluginDiceDraw]) -> Result<usize, PluginStoreError> {
    if draws.len() > MAX_PLUGIN_DICE_DRAWS {
        return Err(PluginStoreError::DiceCount);
    }
    let mut cursor = 0_usize;
    let mut total = 0_usize;
    for draw in draws {
        if draw.expression.trim().is_empty()
            || draw.expression.len() > MAX_PLUGIN_DICE_EXPRESSION_BYTES
        {
            return Err(PluginStoreError::DiceInvalid);
        }
        let offset = usize::try_from(draw.offset).map_err(|_| PluginStoreError::DiceInvalid)?;
        let bytes = usize::try_from(draw.bytes).map_err(|_| PluginStoreError::DiceInvalid)?;
        if offset != cursor || bytes % 8 != 0 {
            return Err(PluginStoreError::DiceInvalid);
        }
        let end = offset
            .checked_add(bytes)
            .ok_or(PluginStoreError::DiceInvalid)?;
        if end > MAX_PLUGIN_DICE_ENTROPY_BYTES {
            return Err(PluginStoreError::DiceInvalid);
        }
        cursor = end;
        let value = serde_json::to_value(draw).map_err(|_| PluginStoreError::NotJson)?;
        total = total
            .checked_add(value_size(&value, MAX_PLUGIN_DICE_ROLL_BYTES)?)
            .ok_or(PluginStoreError::BatchBytes)?;
    }
    Ok(total)
}
