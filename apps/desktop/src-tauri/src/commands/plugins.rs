//! Plugin entry points share one install path for local, hosted and remote campaigns.

use super::events::emit_local_events;
use super::{AppState, GameSnapshotReplaced};
use crate::error::IpcError;
use crate::remote::RemoteStatus;
use dnd_protocol::IntentOutcome;
use tauri::{AppHandle, Runtime, State};
use tauri_plugin_dialog::DialogExt;
use tauri_specta::Event;

/// The plugins shipped with the app.
#[tauri::command]
#[specta::specta]
pub fn plugin_bundled() -> Vec<crate::plugins::BundledPlugin> {
    crate::plugins::bundled()
}

/// Installs a bundled plugin into the open campaign.
#[tauri::command]
#[specta::specta]
pub async fn plugin_install_bundled<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    id: String,
) -> Result<IntentOutcome, IpcError> {
    let package = crate::bundled::package(&id)
        .ok_or_else(|| IpcError::user("not_found", format!("no bundled plugin {id}")))?;
    install_package(&app, &state, package.to_vec()).await
}

/// Installs a `.dndplugin` the window received as a dropped file (ADR-0058). The same path as the
/// file dialog: validation, hash and dependency checks happen in one place.
#[tauri::command]
#[specta::specta]
pub async fn plugin_install_bytes<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    name: String,
    bytes: Vec<u8>,
) -> Result<IntentOutcome, IpcError> {
    if !name.to_lowercase().ends_with(".dndplugin") {
        return Err(IpcError::user(
            "unexpected_file",
            "a plugin must be a .dndplugin file",
        ));
    }
    install_package(&app, &state, bytes).await
}

/// Asks for a `.dndplugin` file and installs it into the open campaign. `None` if cancelled.
#[tauri::command]
#[specta::specta]
pub async fn plugin_install_file<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> Result<Option<IntentOutcome>, IpcError> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .add_filter("DndStudio plugin", &["dndplugin"])
        .pick_file(move |file| {
            let _ = tx.send(file.and_then(|f| f.into_path().ok()));
        });
    let Some(path) = rx.await.ok().flatten() else {
        return Ok(None);
    };
    let limit = dnd_plugin::PackageLimits::default().max_package_bytes;
    if std::fs::metadata(&path)?.len() > limit {
        return Err(IpcError::user(
            "too_large",
            "the plugin package is too large",
        ));
    }
    let bytes = std::fs::read(&path)?;
    install_package(&app, &state, bytes).await.map(Some)
}

/// Installs a package that came from the catalog (already verified by the caller) through the same
/// path as the file dialog: the loader re-checks it, dependencies are resolved, a hosted campaign
/// uploads it, and the UI receives the usual snapshot events.
pub(crate) async fn install_catalog_package<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    bytes: Vec<u8>,
) -> Result<IntentOutcome, IpcError> {
    install_package(app, state, bytes).await
}

async fn install_package<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    package: Vec<u8>,
) -> Result<IntentOutcome, IpcError> {
    let remote = state.remote.lock().await.clone();
    if let Some(remote) = remote {
        let info = remote.info();
        let binding = format!("{}/{}", info.server, info.session_id);
        let owner = remote.campaign_info().user_id;
        if info.hosted && matches!(remote.status(), RemoteStatus::Reconnecting { .. }) {
            let mut guard = state.server.lock().await;
            let local = guard.as_mut().ok_or_else(IpcError::no_campaign)?;
            crate::remote::check_replica(local.db(), owner, &binding).await?;
            let (outcome, _) = crate::plugins::install(local, &package).await?;
            if let Err(error) = GameSnapshotReplaced(local.snapshot()).emit(app) {
                tracing::error!(%error, "failed to emit offline plugin snapshot");
            }
            return Ok(outcome);
        }
        let replica = if info.hosted {
            let guard = state.server.lock().await;
            if let Some(local) = guard.as_ref() {
                crate::remote::check_replica(local.db(), owner, &binding).await?;
                Some(
                    local
                        .folder()
                        .join(crate::local_server::ASSETS_DIR)
                        .join("plugins"),
                )
            } else {
                None
            }
        } else {
            None
        };
        let directory = match replica {
            Some(directory) => directory,
            None => state
                .dirs
                .get()
                .ok_or_else(|| {
                    IpcError::internal("not_ready", "app directories are not initialized")
                })?
                .asset_cache
                .clone(),
        };
        return remote.install_plugin(package, &directory).await;
    }
    let mut guard = state.server.lock().await;
    let server = guard.as_mut().ok_or_else(IpcError::no_campaign)?;
    let (outcome, batch) = crate::plugins::install(server, &package).await?;
    emit_local_events(app, batch);
    Ok(outcome)
}
