//! Intent submission and its existing offline routing and error policies.

use super::events::emit_local_events;
// Specta exports the original unqualified link verbatim into bindings.ts.
#[allow(unused_imports)]
use super::GameEventsEmitted;
use super::{AppState, GameSnapshotReplaced};
use crate::error::IpcError;
use crate::remote::RemoteStatus;
use dnd_protocol::{IntentEnvelope, IntentOutcome};
use tauri::{AppHandle, Runtime, State};
use tauri_specta::Event;

/// Applies an intent through the game core and commits the resulting events. Only then are they
/// broadcast as [`GameEventsEmitted`], so every view updates the same way for local and remote
/// play and never shows an event that is not on disk.
#[tauri::command]
#[specta::specta]
pub async fn submit_intent<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    envelope: IntentEnvelope,
) -> Result<IntentOutcome, IpcError> {
    // Cloned out of the lock: the round trip to the server must not block other commands.
    let remote = state.remote.lock().await.clone();
    if let Some(remote) = remote {
        if remote.info().hosted && matches!(remote.status(), RemoteStatus::Reconnecting { .. }) {
            // Only the GM's own copy may run ahead of the session, and only for edits the GM
            // decides alone (ADR-0055). Everything else either belongs to the transport's short
            // queue or is refused with a reason.
            match crate::sync::classify(&envelope.intent) {
                crate::sync::OfflineClass::Queued => {
                    let mut guard = state.server.lock().await;
                    if let Some(local) = guard.as_mut() {
                        let (outcome, _) = local.submit_offline(&envelope).await?;
                        GameSnapshotReplaced(local.snapshot())
                            .emit(&app)
                            .map_err(|e| IpcError::internal("emit_failed", e.to_string()))?;
                        return Ok(outcome);
                    }
                }
                crate::sync::OfflineClass::Live => {
                    // Chat and token movement go through the transport, which holds them for a
                    // few minutes; the authority's order is preserved, nothing is pre-executed.
                }
                crate::sync::OfflineClass::Refused(reason) => {
                    return Err(IpcError::user(
                        "offline_unsupported",
                        format!(
                            "this action cannot be done while the session is unreachable: {reason}"
                        ),
                    ));
                }
            }
        }
        // The batch comes back from the server like everyone else's.
        return remote.submit(envelope).await;
    }
    let mut guard = state.server.lock().await;
    let server = guard.as_mut().ok_or_else(IpcError::no_campaign)?;
    let (outcome, batch) = server.submit(&envelope).await?;
    // Emit while still holding the lock, so events reach the UI in sequence order.
    emit_local_events(&app, batch);
    drop(guard);
    Ok(outcome)
}
