//! The helper side: one fresh realm, one bounded result.
//!
//! The worker never touches the filesystem, the network, the campaign database or the IPC layer.
//! It receives a source bundle and an immutable snapshot, evaluates them under the fixed profile
//! and reports what happened. Realm state does not survive an invocation, so no top-level counter
//! or closure becomes untracked game state.
//!
//! The Prelude SDK v0 (ADR-0067) is installed here, between the bootstrap and the guest source:
//! the bridge function and the bootstrap JSON go in, the prelude builds `ctx`, both globals are
//! removed, and only then does guest source run. Effects stay in [`SdkState`] until the guest
//! finishes; a refusal anywhere discards the whole batch.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use rquickjs::{Context, Function, Runtime, context::intrinsic};
use serde_json::json;

use crate::fencing::{GuestReport, REQUEST_VERSION};
use crate::frame::RequestFrame;
use crate::outcome::GuestOutcome;
use crate::profile::{BOOTSTRAP, PRELUDE, PROFILE_ID};
use crate::sdk::{SDK_VERSION, SdkState};
use crate::store::PluginNamespace;

/// Longest diagnostic echoed back, in characters.
const MAX_DETAIL_CHARS: usize = 256;

/// Evaluates one request and returns the report to send.
pub fn run(request: &RequestFrame) -> GuestReport {
    let invocation = request.invocation.clone();
    if request.version != REQUEST_VERSION
        || request.budget.effect_count == 0
        || request.budget.effect_bytes == 0
    {
        return GuestReport::new(invocation, GuestOutcome::InvalidRequest).with_detail(
            "unsupported request version or missing positive effect budget".to_owned(),
        );
    }
    if request.profile != PROFILE_ID {
        return GuestReport::new(invocation, GuestOutcome::InvalidRequest).with_detail(format!(
            "unknown profile {}; this helper serves {PROFILE_ID}",
            request.profile
        ));
    }
    let namespace = match PluginNamespace::new(
        &request.invocation.package_sha256,
        request.invocation.generation,
    ) {
        Ok(namespace) => namespace,
        Err(_) => {
            return GuestReport::new(invocation, GuestOutcome::InvalidRequest)
                .with_detail("the invocation identity is not a usable store namespace".to_owned());
        }
    };
    let mut sdk = SdkState::new(
        namespace,
        request.snapshot.store.clone(),
        request.budget.cache_entries,
        Duration::from_millis(request.budget.cache_ttl_ms),
        request.budget.effect_count,
        request.budget.effect_bytes,
    );
    if let Some(hex) = &request.dice_pad {
        match decode_hex(hex) {
            Some(pad) => sdk = sdk.with_dice_pad(pad),
            None => {
                return GuestReport::new(invocation, GuestOutcome::InvalidRequest)
                    .with_detail("the dice pad is not lowercase hex".to_owned());
            }
        }
    }
    let state = Rc::new(RefCell::new(sdk));
    let evaluated = evaluate(request, &state);
    // A budget refusal outranks the SDK: the guest did not finish, and reporting a quiet SDK
    // refusal would hide an interrupted or runaway invocation from the caller's statistics.
    if let Err((outcome, detail)) = &evaluated
        && matches!(
            outcome,
            GuestOutcome::Interrupt | GuestOutcome::MemoryLimit | GuestOutcome::StackLimit
        )
    {
        return GuestReport::new(invocation, *outcome).with_detail(detail.clone());
    }
    // A refused SDK operation otherwise outranks the guest's own return value: the batch is gone,
    // and the report must say why instead of looking like a successful call with no effects.
    if let Some(code) = state.borrow().poisoned() {
        return GuestReport::new(invocation, GuestOutcome::SdkError).with_detail(code.to_owned());
    }
    match evaluated {
        Ok(value) if value.len() > request.budget.result_bytes => {
            GuestReport::new(invocation, GuestOutcome::OutputLimit)
                .with_detail("the value exceeds the output budget".to_owned())
        }
        Ok(value) => match Rc::try_unwrap(state) {
            Ok(state) => GuestReport::new(invocation, GuestOutcome::Ok)
                .with_value(value)
                .with_effects(state.into_inner().into_effects()),
            Err(_) => GuestReport::new(invocation, GuestOutcome::HostError)
                .with_detail("SDK state remained borrowed after evaluation".to_owned()),
        },
        // A failed invocation reports no effects at all; nothing is committed from an error path.
        Err((outcome, detail)) => GuestReport::new(invocation, outcome).with_detail(detail),
    }
}

/// Installs the profile and the prelude, then evaluates the guest source.
fn evaluate(
    request: &RequestFrame,
    state: &Rc<RefCell<SdkState>>,
) -> Result<String, (GuestOutcome, String)> {
    let view = serde_json::from_str::<serde_json::Value>(&request.snapshot.view)
        .map_err(|_| invalid(&request.snapshot.view, "the view is not JSON"))?;
    if !view.is_object() {
        return Err(invalid(
            &request.snapshot.view,
            "the view must be a JSON object",
        ));
    }
    let namespace = state.borrow().namespace().clone();
    // Identity the guest may see: its own content hash and generation, which is exactly the
    // namespace its store reads and writes. There is no id/version claim here: those belong to the
    // package slice (EV-1.5) and a guest cannot assert them.
    let bootstrap = json!({
        "plugin": {
            "contentSha256": namespace.content_sha256,
            "generation": namespace.generation,
            "sdkVersion": SDK_VERSION,
        },
        "view": view,
    })
    .to_string();

    let runtime = Runtime::new().map_err(host_error)?;
    runtime.set_memory_limit(to_usize(request.budget.vm_bytes));
    runtime.set_max_stack_size(to_usize(request.budget.stack_bytes));
    let interrupted = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&interrupted);
    let deadline = Instant::now() + Duration::from_millis(request.budget.guest_wall_ms);
    runtime.set_interrupt_handler(Some(Box::new(move || {
        let stop = Instant::now() >= deadline;
        if stop {
            flag.store(true, Ordering::Relaxed);
        }
        stop
    })));
    let context =
        Context::custom::<(intrinsic::Eval, intrinsic::Json)>(&runtime).map_err(host_error)?;
    let result: Result<Option<String>, (rquickjs::Error, Option<String>)> = context.with(|ctx| {
        ctx.eval::<(), _>(BOOTSTRAP)
            .map_err(|error| (error, None))?;
        let shared = Rc::clone(state);
        let bridge = Function::new(
            ctx.clone(),
            move |operation: rquickjs::String<'_>,
                  first: rquickjs::String<'_>,
                  second: rquickjs::String<'_>| {
                crate::bridge::dispatch(&shared, operation, first, second)
            },
        )
        .map_err(|error| (error, None))?;
        ctx.globals()
            .set("__sdk", bridge)
            .map_err(|error| (error, None))?;
        ctx.globals()
            .set("__sdk_bootstrap", bootstrap)
            .map_err(|error| (error, None))?;
        ctx.eval::<(), _>(PRELUDE).map_err(|error| (error, None))?;
        match ctx
            .eval::<rquickjs::String<'_>, _>(request.source.as_str())
            .and_then(|value| value.to_cstring()?.validate())
        {
            Ok(value) if value.len() > request.budget.result_bytes => Ok(None),
            Ok(value) => Ok(Some(value.as_str().to_owned())),
            Err(error) => {
                let exception = ctx.catch();
                let message = exception
                    .as_object()
                    .and_then(|object| object.get::<_, String>("message").ok());
                Err((error, message))
            }
        }
    });
    result
        .map_err(|(error, message)| classify(error, message, &interrupted))?
        .ok_or_else(|| {
            (
                GuestOutcome::OutputLimit,
                "the value exceeds the output budget".to_owned(),
            )
        })
}

fn invalid(source: &str, detail: &str) -> (GuestOutcome, String) {
    let context: String = source.chars().take(MAX_DETAIL_CHARS).collect();
    (GuestOutcome::InvalidRequest, format!("{detail}: {context}"))
}

fn host_error(error: rquickjs::Error) -> (GuestOutcome, String) {
    let detail: String = error.to_string().chars().take(MAX_DETAIL_CHARS).collect();
    (GuestOutcome::HostError, detail)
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

fn decode_hex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    let mut bytes = Vec::with_capacity(text.len() / 2);
    for index in (0..text.len()).step_by(2) {
        let byte = u8::from_str_radix(text.get(index..index + 2)?, 16).ok()?;
        if !text[index..index + 2]
            .bytes()
            .all(|digit| digit.is_ascii_digit() || (b'a'..=b'f').contains(&digit))
        {
            return None;
        }
        bytes.push(byte);
    }
    Some(bytes)
}

fn to_usize(value: u64) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}
