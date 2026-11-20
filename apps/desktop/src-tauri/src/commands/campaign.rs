//! Campaign lifecycle, recovery and native file dialogs.

use super::AppState;
use crate::error::IpcError;
use crate::local_server::{CAMPAIGN_FILE, CampaignInfo, LocalServer, folder_name};
use dnd_protocol::IntentEnvelope;
use std::path::PathBuf;
use tauri::{AppHandle, Runtime, State};
use tauri_plugin_dialog::DialogExt;

/// Asks the user for a parent folder (native dialog, run from Rust so the webview never supplies
/// paths) and creates the campaign there. `None` if the dialog was cancelled.
#[tauri::command]
#[specta::specta]
pub async fn campaign_create<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    name: String,
    system: Option<String>,
) -> Result<Option<CampaignInfo>, IpcError> {
    let Some(parent) = pick_folder(&app).await else {
        return Ok(None);
    };
    let mut server = LocalServer::create(&parent, &name).await?;
    if let Some(system) = system {
        // A new campaign with a bundled rule system (ADR-0023): installed and chosen before the
        // UI ever sees the campaign, so no events need to reach it.
        let package = crate::bundled::package(&system)
            .ok_or_else(|| IpcError::user("not_found", format!("no bundled plugin {system}")))?;
        crate::plugins::install(&mut server, package).await?;
        let envelope = IntentEnvelope {
            intent_id: dnd_protocol::IntentId::new_v7(),
            expected_version: None,
            ts_ms: 0,
            intent: dnd_protocol::Intent::SetSystemPlugin { id: Some(system) },
        };
        server.submit(&envelope).await?;
    }
    replace_open(&state, server).await.map(Some)
}

/// Asks the user for a campaign folder and opens it. `None` if the dialog was cancelled.
/// A corrupted file yields a `Recoverable` `campaign_corrupt` error; the UI then offers
/// [`campaign_restore_backup`].
#[tauri::command]
#[specta::specta]
pub async fn campaign_open<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> Result<Option<CampaignInfo>, IpcError> {
    let Some(folder) = pick_folder(&app).await else {
        return Ok(None);
    };
    match LocalServer::open(&folder).await {
        Ok(server) => replace_open(&state, server).await.map(Some),
        Err(e) => {
            if e.code == "campaign_corrupt" {
                *state.last_corrupt.lock().await = Some(folder);
            }
            Err(e)
        }
    }
}

/// Opens a campaign without activating its plugins, triggers or saved rules process (ADR-0057).
/// Nothing is deleted: the file is untouched and a normal open restores everything.
#[tauri::command]
#[specta::specta]
pub async fn campaign_open_safe<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> Result<Option<CampaignInfo>, IpcError> {
    let Some(folder) = pick_folder(&app).await else {
        return Ok(None);
    };
    let server = LocalServer::open_safe(&folder).await?;
    replace_open(&state, server).await.map(Some)
}

/// Reopens the current campaign in Safe Mode. The open campaign is closed and opened again from
/// the same folder; any unsaved edit is already on disk (write-through), so nothing is lost.
#[tauri::command]
#[specta::specta]
pub async fn campaign_reopen_safe(state: State<'_, AppState>) -> Result<CampaignInfo, IpcError> {
    let folder = {
        let guard = state.server.lock().await;
        let server = guard.as_ref().ok_or_else(IpcError::no_campaign)?;
        PathBuf::from(server.info().path)
    };
    let server = LocalServer::open_safe(&folder).await?;
    replace_open(&state, server).await
}

/// Whether the open campaign runs without its rules (ADR-0057).
#[tauri::command]
#[specta::specta]
pub async fn campaign_safe_mode(state: State<'_, AppState>) -> Result<bool, IpcError> {
    Ok(state
        .server
        .lock()
        .await
        .as_ref()
        .is_some_and(LocalServer::safe_mode))
}

/// Replaces the corrupted campaign file (from the last failed open) with its newest backup and
/// opens it. The damaged file is kept as `campaign.sqlite.corrupt`.
#[tauri::command]
#[specta::specta]
pub async fn campaign_restore_backup(state: State<'_, AppState>) -> Result<CampaignInfo, IpcError> {
    let folder =
        state.last_corrupt.lock().await.take().ok_or_else(|| {
            IpcError::user("nothing_to_restore", "no corrupted campaign to restore")
        })?;
    let backup = dnd_db::restore_latest_backup(&folder.join(CAMPAIGN_FILE))?;
    tracing::warn!(folder = %folder.display(), backup = %backup.display(), "restored from backup");
    let server = LocalServer::open(&folder).await?;
    replace_open(&state, server).await
}

/// Asks where to save and writes the open campaign's archive there (CLAUDE.md §6), originals
/// included. Returns the file written, or `None` if the dialog was cancelled.
#[tauri::command]
#[specta::specta]
pub async fn campaign_export<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> Result<Option<String>, IpcError> {
    let name = {
        let guard = state.server.lock().await;
        let server = guard.as_ref().ok_or_else(IpcError::no_campaign)?;
        folder_name(&server.info().name)
    };
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .add_filter("DndStudio", &["zip"])
        .set_file_name(format!("{name}.zip"))
        .save_file(move |file| {
            let _ = tx.send(file.and_then(|f| f.into_path().ok()));
        });
    let Some(out) = rx.await.ok().flatten() else {
        return Ok(None);
    };
    let guard = state.server.lock().await;
    let server = guard.as_ref().ok_or_else(IpcError::no_campaign)?;
    server.export(&out, true).await?;
    Ok(Some(out.display().to_string()))
}

/// Asks for an archive and a parent folder, unpacks the campaign into a new folder there and
/// opens it. `None` if a dialog was cancelled.
#[tauri::command]
#[specta::specta]
pub async fn campaign_import<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> Result<Option<CampaignInfo>, IpcError> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .add_filter("DndStudio", &["zip"])
        .pick_file(move |file| {
            let _ = tx.send(file.and_then(|f| f.into_path().ok()));
        });
    let Some(archive) = rx.await.ok().flatten() else {
        return Ok(None);
    };
    let Some(parent) = pick_folder(&app).await else {
        return Ok(None);
    };
    let folder = crate::local_server::import(&archive, &parent).await?;
    let server = LocalServer::open(&folder).await?;
    replace_open(&state, server).await.map(Some)
}

#[tauri::command]
#[specta::specta]
pub async fn campaign_close(state: State<'_, AppState>) -> Result<(), IpcError> {
    if let Some(remote) = state.remote.lock().await.take() {
        remote.close();
    }
    if let Some(server) = state.server.lock().await.take() {
        server.close().await?;
    }
    Ok(())
}

/// Ctrl+S: forces a WAL checkpoint, so `campaign.sqlite` alone is fully up to date (e.g. before
/// copying it). Game data is already durable without it (write-through, ADR-0014).
#[tauri::command]
#[specta::specta]
pub async fn campaign_checkpoint(state: State<'_, AppState>) -> Result<(), IpcError> {
    // On a session server the data is the server's to keep.
    if state.remote.lock().await.is_some() {
        return Ok(());
    }
    let guard = state.server.lock().await;
    guard
        .as_ref()
        .ok_or_else(IpcError::no_campaign)?
        .checkpoint()
        .await
}

async fn replace_open(state: &AppState, server: LocalServer) -> Result<CampaignInfo, IpcError> {
    if let Some(remote) = state.remote.lock().await.take() {
        remote.close();
    }
    let info = server.info();
    let previous = state.server.lock().await.replace(server);
    if let Some(previous) = previous {
        previous.close().await?;
    }
    Ok(info)
}

async fn pick_folder<R: Runtime>(app: &AppHandle<R>) -> Option<PathBuf> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_folder(move |folder| {
        let _ = tx.send(folder.and_then(|f| f.into_path().ok()));
    });
    rx.await.ok().flatten()
}
