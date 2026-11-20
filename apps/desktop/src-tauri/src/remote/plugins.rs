//! Plugins for remote play.

use std::path::Path;

use dnd_protocol::{IntentEnvelope, IntentOutcome, Role};

use crate::error::IpcError;

use super::{RemoteSession, RemoteStatus};

impl RemoteSession {
    /// Installs a checked package through the same authoritative intent pipeline as local play.
    pub async fn install_plugin(
        &self,
        bytes: Vec<u8>,
        directory: &Path,
    ) -> Result<IntentOutcome, IpcError> {
        if !matches!(self.role, Role::Gm | Role::CoGm) {
            return Err(IpcError::user("forbidden", "only GM roles install plugins"));
        }
        if self.status() != RemoteStatus::Online {
            return Err(IpcError::user("offline", "the session is not connected"));
        }
        let (bytes, package) = tokio::task::spawn_blocking(move || {
            crate::plugins::prepare(&bytes).map(|package| (bytes, package))
        })
        .await
        .map_err(|e| IpcError::internal("plugin_failed", e.to_string()))??;
        self.with_state(|state| crate::plugins::check_dependencies(state, &package.manifest))
            .ok_or_else(|| IpcError::user("connecting", "waiting for the server"))??;
        let sha = package.sha256.clone();
        let plugin = Box::new(package.to_dto());
        drop(package);
        crate::plugins::keep_package(directory, &sha, &bytes).await?;
        self.http
            .upload_asset(self.entry.session_id, &self.token, &sha, "plugin", bytes)
            .await?;
        let outcome = self
            .submit(IntentEnvelope {
                intent_id: dnd_protocol::IntentId::new_v7(),
                expected_version: None,
                ts_ms: 0,
                intent: dnd_protocol::Intent::InstallPlugin { plugin },
            })
            .await?;
        if let IntentOutcome::Rejected {
            reason: dnd_protocol::RejectReason::Invalid { field },
        } = &outcome
        {
            let code = match field.as_str() {
                "plugin.incompatible_app" => Some("incompatible_app"),
                "plugin.missing_dependency" => Some("missing_dependency"),
                "plugin.dependency_version_mismatch" => Some("dependency_version_mismatch"),
                "plugin.package" => Some("invalid_archive"),
                _ => None,
            };
            if let Some(code) = code {
                return Err(IpcError::user(
                    code,
                    "the server rejected the plugin package",
                ));
            }
        }
        Ok(outcome)
    }

    /// An installed plugin's immutable package, verified even when read from the disk cache.
    pub async fn plugin_package(&self, sha256: &str, cache: &Path) -> Result<Vec<u8>, IpcError> {
        if !dnd_assets::is_sha256_hex(sha256) {
            return Err(IpcError::user("invalid_asset", "invalid plugin hash"));
        }
        let path = cache.join(format!("{sha256}.dndplugin"));
        if let Some(bytes) = crate::plugins::read_verified_package(&path, sha256).await {
            return Ok(bytes);
        }
        let bytes = self
            .http
            .plugin_package(self.entry.session_id, &self.token, sha256)
            .await?;
        if tokio::fs::create_dir_all(cache).await.is_ok() {
            let partial = cache.join(format!("{sha256}.{}.partial", uuid::Uuid::now_v7()));
            if tokio::fs::write(&partial, &bytes).await.is_ok() {
                // Only a failed hash/size check reaches this branch for an existing cache file.
                tokio::fs::remove_file(&path).await.ok();
                tokio::fs::rename(&partial, &path).await.ok();
            }
            tokio::fs::remove_file(partial).await.ok();
        }
        Ok(bytes)
    }
}
