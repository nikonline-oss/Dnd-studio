//! Declarative action interpreter façade. System rules remain in packages.
//! Dispatch, eligibility, movement, execution, damage and validation have explicit owners.

use dnd_protocol::RejectReason;

mod availability;
mod damage;
mod dispatch;
mod events;
mod execution;
mod lifecycle;
mod movement;
mod validation;

pub(crate) use availability::{action_costs, character, eligible, eligible_base, number, resource};
pub(crate) use damage::apply_damage;
pub(crate) use dispatch::apply;
pub(crate) use events::{emit, roll_event, runtime_event};
pub(crate) use execution::{ExecutionPhase, execute, execute_body};
pub(crate) use lifecycle::after;
pub(crate) use validation::{check_evaluation, validate};

fn invalid() -> RejectReason {
    RejectReason::invalid("plugin_action")
}
