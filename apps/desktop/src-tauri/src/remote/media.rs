//! Media for remote play.

use std::path::Path;

use dnd_protocol::{IntentEnvelope, IntentOutcome, Role};

use crate::error::IpcError;

use super::{RemoteSession, RemoteStatus};

impl RemoteSession {
    /// Register an imported sound only after its verified bytes reach the authoritative server.
    pub async fn register_audio(
        &self,
        audio: &dnd_assets::ImportedAudio,
        directory: &Path,
        name: Option<String>,
    ) -> Result<dnd_protocol::AssetId, IpcError> {
        self.register_asset(crate::assets::audio_dto(audio, name), directory)
            .await
    }

    /// Import a picture with its WebP derivatives before announcing it to the session.
    pub async fn register_image(
        &self,
        image: &dnd_assets::Imported,
        directory: &Path,
        name: Option<String>,
    ) -> Result<dnd_protocol::AssetId, IpcError> {
        self.register_asset(crate::assets::asset_dto(image, name), directory)
            .await
    }

    /// A map's metadata is submitted only after its background has been registered.
    pub async fn import_map(
        &self,
        image: &dnd_assets::Imported,
        directory: &Path,
        name: String,
        original_name: Option<String>,
    ) -> Result<crate::assets::MapImported, IpcError> {
        let asset_id = self.register_image(image, directory, original_name).await?;
        let map_id = dnd_protocol::MapId::new_v7();
        match self
            .submit(IntentEnvelope {
                intent_id: dnd_protocol::IntentId::new_v7(),
                expected_version: None,
                ts_ms: 0,
                intent: dnd_protocol::Intent::CreateMap {
                    id: map_id,
                    name,
                    description: String::new(),
                    background_asset_id: Some(asset_id),
                    width: i64::from(image.width),
                    height: i64::from(image.height),
                    grid: dnd_protocol::Grid::default(),
                    visible_to_players: false,
                },
            })
            .await?
        {
            IntentOutcome::Accepted { .. } => Ok(crate::assets::MapImported {
                map_id,
                downscaled: image.downscaled,
                source_width: image.source_width,
                source_height: image.source_height,
            }),
            IntentOutcome::Rejected { reason } => {
                Err(IpcError::user(reason.code(), reason.to_string()))
            }
        }
    }

    async fn register_asset(
        &self,
        asset: dnd_protocol::AssetDto,
        directory: &Path,
    ) -> Result<dnd_protocol::AssetId, IpcError> {
        use dnd_protocol::{Intent, RejectReason};
        if !matches!(self.role, Role::Gm | Role::CoGm) {
            return Err(IpcError::user("forbidden", "only GM roles import assets"));
        }
        if self.status() != RemoteStatus::Online {
            return Err(IpcError::user("offline", "the session is not connected"));
        }
        let sha = asset.sha256.clone();
        let usage = asset.usage;
        if let Some(id) = self.asset_by_hash(usage, &sha) {
            return Ok(id);
        }
        self.upload_asset_files(directory, &asset).await?;
        let id = asset.id;
        match self
            .submit(IntentEnvelope {
                intent_id: dnd_protocol::IntentId::new_v7(),
                expected_version: None,
                ts_ms: 0,
                intent: Intent::RegisterAsset {
                    asset: Box::new(asset),
                },
            })
            .await?
        {
            IntentOutcome::Accepted { .. } => Ok(id),
            IntentOutcome::Rejected {
                reason: RejectReason::AlreadyExists,
            } => {
                // A concurrent import can win before its event reaches this view. Read the
                // canonical id after resync; never invent an optimistic asset in the snapshot.
                self.connection.resync();
                let wait = async {
                    loop {
                        let changed = self.view_changed.notified();
                        tokio::pin!(changed);
                        changed.as_mut().enable();
                        if let Some(id) = self.asset_by_hash(usage, &sha) {
                            return Some(id);
                        }
                        if matches!(self.status(), RemoteStatus::Closed { .. }) {
                            return None;
                        }
                        changed.await;
                    }
                };
                tokio::time::timeout(std::time::Duration::from_secs(5), wait)
                    .await
                    .ok()
                    .flatten()
                    .ok_or_else(|| {
                        IpcError::user(
                            "already_exists",
                            "the imported asset already exists; retry after synchronization",
                        )
                    })
            }
            IntentOutcome::Rejected { reason } => {
                Err(IpcError::user(reason.code(), reason.to_string()))
            }
        }
    }

    fn asset_by_hash(
        &self,
        usage: dnd_protocol::AssetUsage,
        sha: &str,
    ) -> Option<dnd_protocol::AssetId> {
        self.with_state(|state| {
            state
                .assets
                .values()
                .find(|a| a.usage == usage && a.sha256 == sha)
                .map(|a| a.id)
        })
        .flatten()
    }

    pub(super) async fn upload_local_file(
        &self,
        assets: &Path,
        sha: &str,
        kind: &str,
    ) -> Result<(), IpcError> {
        if !dnd_assets::is_sha256_hex(sha) {
            return Err(IpcError::user("invalid_asset", "invalid asset hash"));
        }
        let path = match kind {
            "webp" => assets.join(format!("{sha}.webp")),
            "audio" => assets.join(format!("{sha}.audio")),
            "plugin" => assets.join("plugins").join(format!("{sha}.dndplugin")),
            _ => return Err(IpcError::user("invalid_asset", "unsupported asset kind")),
        };
        if tokio::fs::metadata(&path).await?.len() > 100 * 1024 * 1024 {
            return Err(IpcError::user("too_large", "asset is too large"));
        }
        let bytes = tokio::fs::read(path).await?;
        self.http
            .upload_asset(self.entry.session_id, &self.token, sha, kind, bytes)
            .await?;
        Ok(())
    }

    /// An asset file from the session, through `cache` (files are content-addressed, so a cached
    /// one never goes stale).
    pub async fn asset(&self, sha256: &str, cache: &Path, mime: &str) -> Result<Vec<u8>, IpcError> {
        let extension = match mime {
            "audio/mpeg" => "mp3",
            "audio/ogg" => "ogg",
            "audio/wav" | "audio/x-wav" => "wav",
            "audio/flac" => "flac",
            "audio/mp4" => "m4a",
            "audio/webm" => "webm",
            "image/webp" => "webp",
            _ => return Err(IpcError::user("invalid_asset", "unsupported asset type")),
        };
        let path = cache.join(format!("{sha256}.{extension}"));
        if let Ok(bytes) = tokio::fs::read(&path).await {
            return Ok(bytes);
        }
        let bytes = self
            .http
            .asset(self.entry.session_id, &self.token, sha256)
            .await?;
        if tokio::fs::create_dir_all(cache).await.is_ok() {
            let partial = cache.join(format!("{sha256}.partial"));
            if tokio::fs::write(&partial, &bytes).await.is_ok() {
                tokio::fs::rename(&partial, &path).await.ok();
            }
        }
        Ok(bytes)
    }
}

impl RemoteSession {
    /// Upload each derived file once, in the same order for fresh imports and queued edits.
    pub(super) async fn upload_asset_files(
        &self,
        directory: &Path,
        asset: &dnd_protocol::AssetDto,
    ) -> Result<(), IpcError> {
        if asset.usage == dnd_protocol::AssetUsage::Audio {
            self.upload_local_file(directory, &asset.sha256, "audio")
                .await?;
        } else {
            let mut hashes = std::collections::BTreeSet::new();
            hashes.insert(asset.thumbnail_sha256.as_str());
            hashes.extend(asset.display_sha256.as_deref());
            hashes.extend(asset.tiles.iter().map(|tile| tile.sha256.as_str()));
            for hash in hashes {
                self.upload_local_file(directory, hash, "webp").await?;
            }
        }
        Ok(())
    }
}
