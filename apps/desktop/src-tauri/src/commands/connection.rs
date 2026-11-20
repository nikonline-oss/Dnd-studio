//! Connection handover and the ordered remote replica/event worker.

use super::{AppState, GameEventsEmitted, GameSnapshotReplaced, RemoteStatusChanged};
use crate::error::IpcError;
use crate::local_server::{CampaignInfo, LocalServer};
use crate::remote::{RemoteEntry, RemoteEvent, RemoteSession};
use tauri::{AppHandle, Runtime};
use tauri_specta::Event;

/// Leaves local play (the local campaign is closed, untouched) and connects to the session.
pub(super) async fn go_remote<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    entry: RemoteEntry,
    token: String,
) -> Result<CampaignInfo, IpcError> {
    let replica_path = if entry.hosted {
        entry.local_campaign.clone()
    } else {
        None
    };
    let session_id = entry.session_id;
    let session_binding = format!("{}/{}", entry.server, session_id);
    {
        let mut local = state.server.lock().await;
        if local.as_ref().map(|s| s.folder().display().to_string()) != replica_path {
            let candidate = match &replica_path {
                Some(path) => Some(LocalServer::open(std::path::Path::new(path)).await?),
                None => None,
            };
            if let Some(candidate) = candidate {
                let owner = entry.user_id.ok_or_else(|| {
                    IpcError::user("replica_mismatch", "session owner is missing")
                })?;
                if let Err(error) =
                    crate::remote::check_replica(candidate.db(), owner, &session_binding).await
                {
                    candidate.close().await?;
                    return Err(error);
                }
                if let Some(previous) = local.take() {
                    previous.close().await?;
                }
                *local = Some(candidate);
            } else if let Some(previous) = local.take() {
                previous.close().await?;
            }
        } else if let Some(local) = local.as_ref() {
            let owner = entry
                .user_id
                .ok_or_else(|| IpcError::user("replica_mismatch", "session owner is missing"))?;
            crate::remote::check_replica(local.db(), owner, &session_binding).await?;
        }
    }
    let emitter = app.clone();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let session = RemoteSession::connect(
        entry,
        token,
        dnd_net::ConnectOptions::default(),
        move |event| {
            let _ = tx.send(event);
        },
    )?;
    let info = session.campaign_info();
    if let Some(previous) = state.remote.lock().await.replace(session) {
        previous.close();
    }
    let replicas = state.server.clone();
    let active = state.remote.clone();
    tokio::spawn(async move {
        while let Some(event) = rx.recv().await {
            if active.lock().await.as_ref().map(|r| r.info().session_id) != Some(session_id) {
                break;
            }
            let sent = match event {
                RemoteEvent::Snapshot(snapshot) => GameSnapshotReplaced(*snapshot).emit(&emitter),
                RemoteEvent::Events(batch) => {
                    let mut guard = replicas.lock().await;
                    let matches_session = match guard.as_ref() {
                        Some(local) => {
                            local.db().remote_binding().await.ok().flatten().as_deref()
                                == Some(session_binding.as_str())
                        }
                        None => false,
                    };
                    if let Some(local) = guard.as_mut().filter(|_| matches_session)
                        && let Err(error) = local.replicate(&batch).await
                    {
                        tracing::error!(error = %error, "failed to update offline replica");
                    }
                    GameEventsEmitted(batch).emit(&emitter)
                }
                RemoteEvent::Status(status) => RemoteStatusChanged(status).emit(&emitter),
            };
            if let Err(error) = sent {
                tracing::error!(error = %error, "failed to emit a session event");
            }
        }
    });
    tracing::info!(campaign = %info.path, role = ?info.role, "connected to a session server");
    Ok(info)
}
