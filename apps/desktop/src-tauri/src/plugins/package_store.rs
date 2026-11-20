//! Validated immutable package files shared by local installation and remote caches.

use crate::error::IpcError;
use dnd_plugin::PackageLimits;
use std::path::Path;

pub(crate) async fn keep_package(dir: &Path, sha: &str, bytes: &[u8]) -> Result<(), IpcError> {
    tokio::fs::create_dir_all(dir).await?;
    let path = dir.join(format!("{sha}.dndplugin"));
    if read_verified_package(&path, sha).await.is_some() {
        return Ok(());
    }
    let partial = dir.join(format!("{sha}.{}.partial", uuid::Uuid::now_v7()));
    let result: Result<(), std::io::Error> = async {
        tokio::fs::write(&partial, bytes).await?;
        tokio::fs::rename(&partial, path).await
    }
    .await;
    if result.is_err() {
        tokio::fs::remove_file(partial).await.ok();
    }
    result?;
    Ok(())
}

/// Read only an intact package within the package size limit; misses and broken cache entries
/// are both absent. Callers retain their own download/write/error policy.
pub(crate) async fn read_verified_package(path: &Path, sha: &str) -> Option<Vec<u8>> {
    if tokio::fs::metadata(path)
        .await
        .is_ok_and(|m| m.len() <= PackageLimits::DEFAULT.max_package_bytes)
        && let Ok(bytes) = tokio::fs::read(path).await
        && dnd_assets::sha256_hex(&bytes) == sha
    {
        Some(bytes)
    } else {
        None
    }
}
