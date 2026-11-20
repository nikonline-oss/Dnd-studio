//! Hosting, joining, saved sessions and stopping the connected session.

use super::AppState;
use super::connection::go_remote;
use super::state::dirs;
use crate::error::IpcError;
use crate::local_server::CampaignInfo;
use crate::remote::{HostedSession, RemoteBook, RemoteEntry, RemoteInfo, RemoteSession};
use dnd_protocol::SessionId;
use tauri::{AppHandle, Runtime, State};

/// Uploads the open campaign to a session server. An empty `host_token` uses the saved one.
#[tauri::command]
#[specta::specta]
pub async fn remote_host(
    state: State<'_, AppState>,
    server: String,
    host_token: String,
) -> Result<HostedSession, IpcError> {
    let book = RemoteBook::new(dirs(&state)?.book.clone());
    let guard = state.server.lock().await;
    let local = guard.as_ref().ok_or_else(IpcError::no_campaign)?;
    crate::remote::host(local, &server, &host_token, state.secrets.as_ref(), &book).await
}

/// Joins a session as a player with an invite link, the access code and a name, and plays there.
#[tauri::command]
#[specta::specta]
pub async fn remote_join<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    invite: String,
    access_code: String,
    name: String,
) -> Result<CampaignInfo, IpcError> {
    let book = RemoteBook::new(dirs(&state)?.book.clone());
    let (entry, token) =
        crate::remote::join(&invite, &access_code, &name, state.secrets.as_ref(), &book).await?;
    go_remote(&app, &state, entry, token).await
}

/// Connects to a saved session (hosted or joined before).
#[tauri::command]
#[specta::specta]
pub async fn remote_connect<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    server: String,
    session_id: SessionId,
) -> Result<CampaignInfo, IpcError> {
    let book = RemoteBook::new(dirs(&state)?.book.clone());
    let (entry, token) =
        crate::remote::token_for(&server, session_id, state.secrets.as_ref(), &book).await?;
    go_remote(&app, &state, entry, token).await
}

/// Sessions hosted or joined from this app, newest first.
#[tauri::command]
#[specta::specta]
pub async fn remote_sessions(state: State<'_, AppState>) -> Result<Vec<RemoteEntry>, IpcError> {
    let book = RemoteBook::new(dirs(&state)?.book.clone());
    Ok(crate::remote::sessions(state.secrets.as_ref(), &book))
}

/// Forgets a saved session and its secrets.
#[tauri::command]
#[specta::specta]
pub async fn remote_forget(
    state: State<'_, AppState>,
    server: String,
    session_id: SessionId,
) -> Result<(), IpcError> {
    let book = RemoteBook::new(dirs(&state)?.book.clone());
    crate::remote::forget(&server, session_id, state.secrets.as_ref(), &book)
}

/// Stops the connected session on the server (GM) and leaves it.
#[tauri::command]
#[specta::specta]
pub async fn remote_stop(state: State<'_, AppState>) -> Result<(), IpcError> {
    let remote = state
        .remote
        .lock()
        .await
        .clone()
        .ok_or_else(|| IpcError::user("not_in_remote_session", "not connected to a server"))?;
    let mut replica = state.server.lock().await;
    if let Some(local) = replica.as_ref() {
        remote.sync_pending(local.db()).await?;
        if !local.db().pending_ops().await?.is_empty() {
            return Err(IpcError::user(
                "pending_conflicts",
                "resolve offline edits before stopping the session",
            ));
        }
    }
    remote.stop().await?;
    if replica.is_some() {
        remote.refresh_replica(&mut replica).await?;
    }
    if let Some(local) = replica.as_ref() {
        local.db().set_remote_binding(None).await?;
    }
    drop(replica);
    let info = remote.info();
    let book = RemoteBook::new(dirs(&state)?.book.clone());
    if let Some(mut entry) = book.find(&info.server, info.session_id) {
        entry.local_campaign = None;
        book.save(entry)?;
    }
    if let Some(remote) = state.remote.lock().await.take() {
        remote.close();
    }
    Ok(())
}

/// The connected session, if any.
#[tauri::command]
#[specta::specta]
pub async fn remote_current(state: State<'_, AppState>) -> Result<Option<RemoteInfo>, IpcError> {
    Ok(state.remote.lock().await.as_ref().map(RemoteSession::info))
}
