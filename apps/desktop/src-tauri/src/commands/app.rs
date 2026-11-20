//! Application information and frontend logging commands.

use super::AppState;
use crate::logging::{LogLevel, LogRecord};
use serde::Serialize;
use tauri::State;

/// Static application information for the status bar.
#[derive(Clone, Debug, Serialize, specta::Type)]
pub struct AppInfo {
    pub version: String,
    /// The app failed to shut down cleanly several times in a row (ADR-0057).
    pub safe_mode_suggested: bool,
}

#[tauri::command]
#[specta::specta]
pub fn app_info(state: State<'_, AppState>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        safe_mode_suggested: state
            .unclean_launches
            .load(std::sync::atomic::Ordering::Relaxed)
            >= crate::launch::CRASH_HINT,
    }
}

/// Recent log records for the log panel (live ones arrive as [`LogRecord`] events).
#[tauri::command]
#[specta::specta]
pub fn logs_recent(state: State<'_, AppState>) -> Vec<LogRecord> {
    state.logs.recent()
}

/// Lets the UI write to the application log (e.g. a crashed feature in an error boundary).
#[tauri::command]
#[specta::specta]
pub fn log_frontend(level: LogLevel, message: String) {
    let message: String = message.chars().take(4000).collect();
    match level {
        LogLevel::Error => tracing::error!(target: "frontend", "{message}"),
        LogLevel::Warn => tracing::warn!(target: "frontend", "{message}"),
        LogLevel::Info => tracing::info!(target: "frontend", "{message}"),
        LogLevel::Debug | LogLevel::Trace => tracing::debug!(target: "frontend", "{message}"),
    }
}
