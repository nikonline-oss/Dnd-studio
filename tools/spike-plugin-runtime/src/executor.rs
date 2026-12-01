use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

use rquickjs::{Context, Runtime, context::intrinsic};

use crate::{
    corpus::{Case, Mode},
    report::{Config, Outcome, Report, micros},
};

// A narrow research profile, not a claim that deleting globals creates a full sandbox.
const BOOTSTRAP: &str = r#"
    globalThis.Date = class {
        constructor() { throw new Error('DeterminismViolationError'); }
        static now() { throw new Error('DeterminismViolationError'); }
    };
    Math.random = () => { throw new Error('DeterminismViolationError'); };
"#;

pub fn execute(case: Case, mode: Mode, config: Config) -> Report {
    let started = Instant::now();
    let mut report = Report::new(case, mode, config, Outcome::HostError);
    let result = evaluate(case, config);
    match result {
        Ok((value, bytes)) => {
            report.sampled_vm_bytes = Some(bytes);
            if value.len() > config.max_value_bytes {
                report.outcome = Outcome::OutputLimit;
            } else {
                report.outcome = Outcome::Ok;
                report.value = Some(value);
            }
        }
        Err((outcome, detail, bytes)) => {
            report.outcome = outcome;
            report.detail = Some(detail);
            report.sampled_vm_bytes = bytes;
        }
    }
    report.vm_wall_us = Some(micros(started.elapsed()));
    report
}

type Evaluation = Result<(String, i64), (Outcome, String, Option<i64>)>;

fn evaluate(case: Case, config: Config) -> Evaluation {
    let runtime = Runtime::new().map_err(|e| (Outcome::HostError, e.to_string(), None))?;
    runtime.set_memory_limit(config.vm_memory_bytes);
    runtime.set_max_stack_size(config.stack_bytes);
    let interrupted = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&interrupted);
    let deadline = Instant::now() + Duration::from_millis(config.interrupt_ms);
    runtime.set_interrupt_handler(Some(Box::new(move || {
        let stop = Instant::now() >= deadline;
        if stop {
            flag.store(true, Ordering::Relaxed);
        }
        stop
    })));
    let context = Context::custom::<(intrinsic::Eval, intrinsic::Json)>(&runtime)
        .map_err(|e| (Outcome::HostError, e.to_string(), None))?;
    let result = context.with(|ctx| {
        ctx.eval::<(), _>(BOOTSTRAP)
            .map_err(|error| (error, None))?;
        match ctx.eval::<String, _>(case.source()) {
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
    let bytes = runtime.memory_usage().memory_used_size;
    result
        .map(|value| (value, bytes))
        .map_err(|(error, message)| {
            let detail = message.unwrap_or_else(|| error.to_string());
            let lower = detail.to_ascii_lowercase();
            let outcome = if interrupted.load(Ordering::Relaxed) {
                Outcome::Interrupt
            } else if matches!(error, rquickjs::Error::Allocation)
                || lower.contains("out of memory")
            {
                Outcome::MemoryLimit
            } else if lower.contains("stack overflow")
                || lower.contains("maximum call stack size exceeded")
            {
                Outcome::StackLimit
            } else {
                Outcome::GuestException
            };
            (outcome, detail.chars().take(256).collect(), Some(bytes))
        })
}
