//! Book for remote play.

use std::path::PathBuf;

use dnd_protocol::{Role, SessionId, UserId};
use serde::{Deserialize, Serialize};

use crate::error::IpcError;

/// A session this app hosted or joined (no secrets).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct RemoteEntry {
    /// Local campaign uploaded by this GM; absent for joined and older saved sessions.
    #[serde(default)]
    pub local_campaign: Option<String>,
    pub server: String,
    pub session_id: SessionId,
    pub session_name: String,
    /// Uploaded from this app (its GM key is in the keychain).
    pub hosted: bool,
    /// The participant's name, role and campaign user once joined.
    pub name: Option<String>,
    pub role: Option<Role>,
    pub user_id: Option<UserId>,
    pub invite_url: Option<String>,
    /// The access code, for the GM to pass on (from the keychain, never stored in the list).
    pub access_code: Option<String>,
    #[specta(type = specta_typescript::Number)]
    pub saved_at_ms: i64,
}

/// `remote_sessions.json`.
#[derive(Debug)]
pub struct RemoteBook {
    path: PathBuf,
}

impl RemoteBook {
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Newest first.
    #[must_use]
    pub fn list(&self) -> Vec<RemoteEntry> {
        let mut entries: Vec<RemoteEntry> = std::fs::read(&self.path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        entries.sort_by_key(|e| std::cmp::Reverse(e.saved_at_ms));
        entries
    }

    #[must_use]
    pub fn find(&self, server: &str, session: SessionId) -> Option<RemoteEntry> {
        self.list()
            .into_iter()
            .find(|e| e.server == server && e.session_id == session)
    }

    pub fn save(&self, entry: RemoteEntry) -> Result<(), IpcError> {
        let mut entries: Vec<RemoteEntry> = self
            .list()
            .into_iter()
            .filter(|e| !(e.server == entry.server && e.session_id == entry.session_id))
            .collect();
        entries.push(RemoteEntry {
            access_code: None,
            ..entry
        });
        self.write(&entries)
    }

    pub fn remove(&self, server: &str, session: SessionId) -> Result<(), IpcError> {
        let entries: Vec<RemoteEntry> = self
            .list()
            .into_iter()
            .filter(|e| !(e.server == server && e.session_id == session))
            .collect();
        self.write(&entries)
    }

    fn write(&self, entries: &[RemoteEntry]) -> Result<(), IpcError> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_vec_pretty(entries)
            .map_err(|e| IpcError::internal("storage_error", e.to_string()))?;
        let partial = self.path.with_extension("json.partial");
        std::fs::write(&partial, json)?;
        std::fs::rename(partial, &self.path)?;
        Ok(())
    }
}
