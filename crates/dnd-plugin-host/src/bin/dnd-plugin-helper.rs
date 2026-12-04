//! Disposable helper process: one request frame in, one report frame out.
//!
//! Started only by [`dnd_plugin_host::Host`]. It has no arguments, reads nothing from the
//! environment and starts no child processes. Any failure before a report is written exits with
//! a non-zero status, and the host then reports a helper failure rather than inventing a result.

use std::io;
use std::process::ExitCode;

use dnd_plugin_host::fencing::GuestReport;
use dnd_plugin_host::frame::{
    FrameError, MAX_REQUEST_BYTES, RequestFrame, read_frame, write_frame,
};
use dnd_plugin_host::outcome::GuestOutcome;
use dnd_plugin_host::worker;

fn main() -> ExitCode {
    match serve() {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::from(70),
    }
}

fn serve() -> Result<(), Box<dyn std::error::Error>> {
    let mut stdin = io::stdin().lock();
    let request_bytes = read_frame(&mut stdin, MAX_REQUEST_BYTES)?;
    let request: RequestFrame = serde_json::from_slice(&request_bytes)?;
    let report = worker::run(&request);
    let encoded = serde_json::to_vec(&report)?;
    let mut stdout = io::stdout().lock();
    match write_frame(&mut stdout, &encoded, request.budget.result_bytes) {
        Ok(()) => Ok(()),
        Err(FrameError::TooLarge(_)) => {
            // JSON escaping can push a value that fit in characters over the byte budget.
            let fallback = GuestReport::new(request.invocation, GuestOutcome::OutputLimit)
                .with_detail("the result exceeds the output budget".to_owned());
            let encoded = serde_json::to_vec(&fallback)?;
            write_frame(&mut stdout, &encoded, request.budget.result_bytes)?;
            Ok(())
        }
        Err(error) => Err(error.into()),
    }
}
