//! Application state and startup directories; lock ownership stays with each operation.

use crate::error::IpcError;
use crate::local_server::LocalServer;
use crate::logging::LogBuffer;
use crate::remote::{OsKeychain, RemoteSession, Secrets};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Manager, Runtime};
use tokio::sync::Mutex;

/// Shared application state. A hosted remote session retains a local offline replica (ADR-0004).
#[derive(Debug)]
pub struct AppState {
    pub(crate) server: Arc<Mutex<Option<LocalServer>>>,
    pub(crate) remote: Arc<Mutex<Option<RemoteSession>>>,
    pub(crate) secrets: Arc<dyn Secrets>,
    /// `remote_sessions.json` and the asset cache, known once the app has started.
    pub(crate) dirs: std::sync::OnceLock<Dirs>,
    /// Folder whose open failed as corrupted; the only target `campaign_restore_backup` accepts.
    pub(crate) last_corrupt: Mutex<Option<PathBuf>>,
    /// Consecutive runs that ended without a clean shutdown (ADR-0057).
    pub(crate) unclean_launches: std::sync::atomic::AtomicU32,
    pub(crate) logs: LogBuffer,
}

/// Folders of the app.
#[derive(Debug)]
pub struct Dirs {
    pub data: PathBuf,
    pub book: PathBuf,
    pub asset_cache: PathBuf,
    /// Verified catalog packages (ADR-0060, roadmap R3.4).
    pub catalog_cache: PathBuf,
}

impl AppState {
    #[must_use]
    pub fn new(logs: LogBuffer) -> Self {
        Self {
            server: Arc::default(),
            remote: Arc::default(),
            secrets: Arc::new(OsKeychain),
            dirs: std::sync::OnceLock::new(),
            last_corrupt: Mutex::default(),
            unclean_launches: std::sync::atomic::AtomicU32::new(0),
            logs,
        }
    }
}

pub(super) fn dirs(state: &AppState) -> Result<&super::Dirs, IpcError> {
    state
        .dirs
        .get()
        .ok_or_else(|| IpcError::internal("not_ready", "the app is still starting"))
}

/// Remembers the app's folders (called once at startup).
pub fn init_dirs<R: Runtime>(app: &AppHandle<R>, state: &AppState) -> Result<(), IpcError> {
    let data = app
        .path()
        .app_data_dir()
        .map_err(|e| IpcError::internal("no_data_dir", e.to_string()))?;
    let cache = app
        .path()
        .app_cache_dir()
        .map_err(|e| IpcError::internal("no_cache_dir", e.to_string()))?;
    state.unclean_launches.store(
        crate::launch::begin(&data),
        std::sync::atomic::Ordering::Relaxed,
    );
    let _ = state.dirs.set(Dirs {
        data: data.clone(),
        book: data.join("remote_sessions.json"),
        asset_cache: cache.join("remote-assets"),
        catalog_cache: cache.join("catalog"),
    });
    Ok(())
}
