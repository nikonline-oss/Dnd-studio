//! The helper side: one fresh realm, one bounded result.
//!
//! The worker never touches the filesystem, the network, the campaign database or the IPC layer.
//! It receives a source bundle and an input, evaluates them under the fixed profile and reports
//! what happened. Realm state does not survive an invocation, so no top-level counter or closure
//! becomes untracked game state.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use rquickjs::{Context, Runtime, context::intrinsic};

use crate::fencing::GuestReport;
use crate::frame::{GuestBudget, RequestFrame};
use crate::outcome::GuestOutcome;
use crate::profile::{BOOTSTRAP, PROFILE_ID};

/// Longest diagnostic echoed back, in characters.
const MAX_DETAIL_CHARS: usize = 256;

/// Evaluates one request and returns the report to send.
pub fn run(request: &RequestFrame) -> GuestReport {
    let invocation = request.invocation.clone();
    if request.profile != PROFILE_ID {
        return GuestReport::new(invocation, GuestOutcome::InvalidRequest).with_detail(format!(
            "unknown profile {}; this helper serves {PROFILE_ID}",
            request.profile
        ));
    }
    match evaluate(&request.source, &request.budget) {
        Ok(value) if value.len() > request.budget.result_bytes => {
            GuestReport::new(invocation, GuestOutcome::OutputLimit)
                .with_detail("the value exceeds the output budget".to_owned())
        }
        Ok(value) => GuestReport::new(invocation, GuestOutcome::Ok).with_value(value),
        Err((outcome, detail)) => GuestReport::new(invocation, outcome).with_detail(detail),
    }
}

fn evaluate(source: &str, budget: &GuestBudget) -> Result<String, (GuestOutcome, String)> {
    let runtime = Runtime::new().map_err(|error| (GuestOutcome::HostError, error.to_string()))?;
    runtime.set_memory_limit(to_usize(budget.vm_bytes));
    runtime.set_max_stack_size(to_usize(budget.stack_bytes));
    let interrupted = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&interrupted);
    let deadline = Instant::now() + Duration::from_millis(budget.guest_wall_ms);
    runtime.set_interrupt_handler(Some(Box::new(move || {
        let stop = Instant::now() >= deadline;
        if stop {
            flag.store(true, Ordering::Relaxed);
        }
        stop
    })));
    let context = Context::custom::<(intrinsic::Eval, intrinsic::Json)>(&runtime)
        .map_err(|error| (GuestOutcome::HostError, error.to_string()))?;
    let result: Result<String, (rquickjs::Error, Option<String>)> = context.with(|ctx| {
        ctx.eval::<(), _>(BOOTSTRAP)
            .map_err(|error| (error, None))?;
        match ctx.eval::<String, _>(source) {
            Ok(value) => Ok(value),
            Err(error) => {
                let exception = ctx.catch();
                let message = exception
                    .as_object()
                    .and_then(|object| object.get::<_, String>("message").ok());
                Err((error, message))
            }
        }
    });
    result.map_err(|(error, message)| classify(error, message, &interrupted))
}

/// Maps an engine error to the contract's outcome instead of flattening every failure into one.
fn classify(
    error: rquickjs::Error,
    message: Option<String>,
    interrupted: &AtomicBool,
) -> (GuestOutcome, String) {
    let detail: String = message
        .unwrap_or_else(|| error.to_string())
        .chars()
        .take(MAX_DETAIL_CHARS)
        .collect();
    let lower = detail.to_ascii_lowercase();
    let outcome = if interrupted.load(Ordering::Relaxed) {
        GuestOutcome::Interrupt
    } else if matches!(error, rquickjs::Error::Allocation) || lower.contains("out of memory") {
        GuestOutcome::MemoryLimit
    } else if lower.contains("stack overflow")
        || lower.contains("maximum call stack size exceeded")
        || lower.contains("stack size")
    {
        GuestOutcome::StackLimit
    } else {
        GuestOutcome::GuestException
    };
    (outcome, detail)
}

fn to_usize(value: u64) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}
