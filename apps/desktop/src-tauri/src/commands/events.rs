//! IPC event DTOs and local commit publication.

use crate::remote::RemoteStatus;
use dnd_protocol::{EventBatch, Snapshot};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Runtime};
use tauri_specta::Event;

/// Emitted after every accepted intent with the events it produced — only once they are
/// committed to the campaign file (ADR-0014).
#[derive(Clone, Debug, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
pub struct GameEventsEmitted(pub EventBatch);

/// The server sent a whole new state (connect, reconnect, a visibility change): it replaces the
/// snapshot the UI has (ADR-0022).
#[derive(Clone, Debug, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
pub struct GameSnapshotReplaced(pub Snapshot);

/// The connection to the session server changed.
#[derive(Clone, Debug, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
pub struct RemoteStatusChanged(pub RemoteStatus);

/// Called after a local commit while the caller still holds its server lock, so batches reach
/// the UI in sequence order. Publication failure is logged; the committed outcome is retained.
pub(super) fn emit_local_events<R: Runtime>(app: &AppHandle<R>, batch: Option<EventBatch>) {
    if let Some(batch) = batch
        && let Err(e) = GameEventsEmitted(batch).emit(app)
    {
        tracing::error!(error = %e, "failed to emit game events");
    }
}
