//! What a guest invocation produced, as opposed to what the host failed to do.

use serde::{Deserialize, Serialize};

/// The classified result of one guest invocation.
///
/// The helper reports the guest-side variants; the host only forwards them after fencing. A
/// deterministic refusal (`Interrupt`, `MemoryLimit`, `StackLimit`, `OutputLimit`) is a
/// contract-compliant outcome, not a crash: the host stays usable and the next invocation runs
/// in a fresh realm.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GuestOutcome {
    /// The guest returned a value within budget.
    Ok,
    /// The guest threw a JS exception.
    GuestException,
    /// The guest wall deadline interrupted execution.
    Interrupt,
    /// The VM allocation limit was reached.
    MemoryLimit,
    /// The stack limit was reached.
    StackLimit,
    /// The result exceeded the output budget.
    OutputLimit,
    /// An SDK operation was refused, so the whole staged batch was discarded.
    SdkError,
    /// The request itself was not acceptable to the helper.
    InvalidRequest,
    /// The guest engine failed for a reason it cannot classify further.
    HostError,
}

impl GuestOutcome {
    /// Whether this outcome means the helper or the engine failed, rather than the guest.
    ///
    /// Such a result is reported as a [`HostError`](crate::HostError) so that it feeds the
    /// restart budget instead of reaching the caller as a successful supervision.
    ///
    /// [`SdkError`](Self::SdkError) is a guest mistake, not a helper failure: the SDK refused an
    /// operation and the helper did exactly what the contract requires.
    pub fn is_helper_failure(self) -> bool {
        matches!(self, Self::HostError | Self::InvalidRequest)
    }

    /// Stable machine-readable code.
    pub fn code(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::GuestException => "guest_exception",
            Self::Interrupt => "interrupt",
            Self::MemoryLimit => "memory_limit",
            Self::StackLimit => "stack_limit",
            Self::OutputLimit => "output_limit",
            Self::SdkError => "sdk_error",
            Self::InvalidRequest => "invalid_request",
            Self::HostError => "host_error",
        }
    }
}
