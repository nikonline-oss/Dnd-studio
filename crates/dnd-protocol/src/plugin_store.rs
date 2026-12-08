//! Private authoritative plugin facts; invocation and execution admission are separate.
//!
//! This protocol boundary enforces JS-safe integers in addition to the SDK store rules.
//! It does not claim that the helper and the authoritative validator have identical contracts.

mod budget;
mod dice;
mod model;
mod validation;

pub use budget::{PluginBatchBudget, validate_event_batch};
pub use dice::validate_dice_draws;
pub use model::*;
pub use validation::{
    validate_journal, validate_key, validate_namespace, validate_store_batch, validate_value,
};

#[cfg(test)]
mod tests;
