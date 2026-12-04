//! Package budgets and bounded reads shared by file and ZIP loading.

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use crate::error::{PluginError, PluginResult};

/// Size limits for reading a package. All counted on bytes actually read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PackageLimits {
    /// The `.dndplugin` file itself (compressed).
    pub max_package_bytes: u64,
    pub max_entries: usize,
    /// One JSON document, uncompressed.
    pub max_json_bytes: u64,
    /// One asset, uncompressed.
    pub max_asset_bytes: u64,
    /// Everything, uncompressed.
    pub max_total_bytes: u64,
}

impl PackageLimits {
    pub const DEFAULT: Self = Self {
        max_package_bytes: 256 * 1024 * 1024,
        max_entries: 5_000,
        max_json_bytes: 16 * 1024 * 1024,
        max_asset_bytes: 32 * 1024 * 1024,
        max_total_bytes: 512 * 1024 * 1024,
    };
}

impl Default for PackageLimits {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Shared file ingress: metadata is advisory; the actual read enforces the same byte cap.
pub(super) fn read_file_bytes(path: &Path, max_package_bytes: u64) -> PluginResult<Vec<u8>> {
    let file = File::open(path)?;
    check_package_size(file.metadata()?.len(), max_package_bytes)?;
    read_limited(file, max_package_bytes)
        .map_err(|e| io_or_too_large(e, "the package", max_package_bytes))
}

/// Compressed archive budget shared by bytes, file and explicit verification entry points.
pub(crate) fn check_package_size(size: u64, limit: u64) -> PluginResult<()> {
    if size > limit {
        return Err(too_large("the package", limit));
    }
    Ok(())
}

/// Reads at most `limit` bytes; more is an error (`FileTooLarge`), whatever the header claimed.
pub(super) fn read_limited(reader: impl Read, limit: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::Error::from(io::ErrorKind::FileTooLarge));
    }
    Ok(bytes)
}

pub(super) fn too_large(what: &str, limit: u64) -> PluginError {
    PluginError::TooLarge {
        what: what.to_owned(),
        limit,
    }
}

pub(super) fn io_or_too_large(e: io::Error, what: &str, limit: u64) -> PluginError {
    match e.kind() {
        io::ErrorKind::FileTooLarge => too_large(what, limit),
        _ => PluginError::Io(e),
    }
}
