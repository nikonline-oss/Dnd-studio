//! Reading a `.dndplugin` package (a ZIP) defensively (CLAUDE.md §9).
//!
//! The package comes from a user's file or from the catalog. Same approach as campaign
//! archives (`dnd-db/src/archive.rs`): only whitelisted names are accepted (whole-name matching,
//! so no entry can point outside the package), sizes are counted on the bytes actually read rather
//! than trusted from headers (zip bombs), assets must match the SHA-256 in their names, encrypted
//! entries and symbolic links are refused. Nothing is written to disk here.

use std::fs::File;
use std::path::Path;

use dnd_protocol::TriggerTemplateDto;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::error::PluginResult;
use crate::model::{Compendium, LayoutNode, Manifest, SystemRules};

mod archive;
mod assemble;
mod documents;
pub mod inspection;
mod limits;
mod names;

use archive::extract;
use assemble::assemble;
use limits::{io_or_too_large, read_limited, too_large};

pub use limits::PackageLimits;
pub(crate) use names::is_package_name;
pub use names::{MANIFEST_FILE, SYSTEM_FILE, THEME_FILE};

/// A package that passed every check that does not depend on the environment (app version and
/// other installed plugins are checked by [`crate::check_install`] and [`crate::resolve`]).
#[derive(Clone, Debug, PartialEq)]
pub struct PluginPackage {
    pub theme: Option<dnd_protocol::ThemeDto>,
    /// Lowercase hex SHA-256 of the whole `.dndplugin` file: the package's identity in a campaign.
    pub sha256: String,
    pub manifest: Manifest,
    /// Present exactly when `manifest.kind` is `system`.
    pub system: Option<SystemPackage>,
    /// Sorted by file name.
    pub compendia: Vec<Compendium>,
    /// Trigger templates (ADR-0024), sorted by file name.
    pub trigger_templates: Vec<TriggerTemplateDto>,
    /// Sorted by hash.
    pub assets: Vec<PackageAsset>,
}

/// The rules of a system plugin with its sheet files loaded.
#[derive(Clone, Debug, PartialEq)]
pub struct SystemPackage {
    pub creature_sheet_layout: Option<LayoutNode>,
    pub rules: SystemRules,
    /// The data schema exactly as in the package (JSON Schema subset).
    pub sheet_schema: Value,
    pub sheet_layout: LayoutNode,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageAsset {
    /// Lowercase hex SHA-256 of `bytes`, as in the file name.
    pub sha256: String,
    pub format: AssetFormat,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AssetFormat {
    Webp,
    Png,
}

impl AssetFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Webp => "webp",
            Self::Png => "png",
        }
    }

    fn matches(self, bytes: &[u8]) -> bool {
        match self {
            Self::Png => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
            Self::Webp => bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
        }
    }
}

/// Reads a package from a file, refusing files over `max_package_bytes` before reading them.
/// Returns the file's bytes too: the caller stores exactly those (addressed by `sha256`).
pub fn read_package_file(
    path: &Path,
    limits: PackageLimits,
) -> PluginResult<(PluginPackage, Vec<u8>)> {
    let file = File::open(path)?;
    if file.metadata()?.len() > limits.max_package_bytes {
        return Err(too_large("the package", limits.max_package_bytes));
    }
    let bytes = read_limited(file, limits.max_package_bytes)
        .map_err(|e| io_or_too_large(e, "the package", limits.max_package_bytes))?;
    let package = read_package(&bytes, limits)?;
    Ok((package, bytes))
}

/// Reads and validates a package from its bytes.
pub fn read_package(bytes: &[u8], limits: PackageLimits) -> PluginResult<PluginPackage> {
    if bytes.len() as u64 > limits.max_package_bytes {
        return Err(too_large("the package", limits.max_package_bytes));
    }
    let sha256 = hex_sha256(bytes);
    let files = extract(bytes, limits)?;
    assemble(sha256, files)
}

/// Lowercase hex SHA-256.
pub fn hex_sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
