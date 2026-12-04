//! Defensive extraction of raw whitelisted ZIP entries.

use std::collections::BTreeMap;
use std::io::{self, Cursor};

use zip::ZipArchive;

use crate::error::{PluginError, PluginResult};

use super::limits::{PackageLimits, read_limited, too_large};
use super::names::{
    ASSETS_DIR, COMPENDIA_DIR, Entry, SHEET_DIR, TRIGGERS_DIR, classify, classify_executable_source,
};
use super::{PackageAsset, hex_sha256};

/// Raw contents of the whitelisted entries.
#[derive(Default)]
pub(super) struct Files {
    pub(super) theme: Option<Vec<u8>>,
    pub(super) manifest: Option<Vec<u8>>,
    pub(super) system: Option<Vec<u8>>,
    /// Full name (`sheet/x.json`) → bytes.
    pub(super) sheets: BTreeMap<String, Vec<u8>>,
    pub(super) compendia: BTreeMap<String, Vec<u8>>,
    pub(super) triggers: BTreeMap<String, Vec<u8>>,
    pub(super) assets: BTreeMap<String, PackageAsset>,
    pub(super) sources: BTreeMap<String, Vec<u8>>,
}

pub(super) fn extract(bytes: &[u8], limits: PackageLimits) -> PluginResult<Files> {
    extract_with_profile(bytes, limits, ExtractionProfile::Legacy)
}

#[derive(Clone, Copy)]
pub(super) enum ExtractionProfile {
    Legacy,
    ExecutableSource { max_source_bytes: u64 },
}

impl ExtractionProfile {
    fn classify(self, name: &str) -> Option<Entry> {
        match self {
            Self::Legacy => classify(name),
            Self::ExecutableSource { .. } => classify_executable_source(name),
        }
    }

    fn allows_directory(self, name: &str) -> bool {
        matches!(self, Self::Legacy)
            && matches!(name, SHEET_DIR | COMPENDIA_DIR | TRIGGERS_DIR | ASSETS_DIR)
    }

    fn entry_limit(self, entry: &Entry, limits: PackageLimits) -> u64 {
        match (self, entry) {
            (_, Entry::Asset { .. }) => limits.max_asset_bytes,
            (Self::ExecutableSource { max_source_bytes }, Entry::Source) => max_source_bytes,
            _ => limits.max_json_bytes,
        }
    }
}

/// One traversal for both admission profiles. Classification never comes from package content.
pub(super) fn extract_with_profile(
    bytes: &[u8],
    limits: PackageLimits,
    profile: ExtractionProfile,
) -> PluginResult<Files> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(zip_error)?;
    if zip.len() > limits.max_entries {
        return Err(too_large("the number of files", limits.max_entries as u64));
    }
    // Duplicate names (the zip crate would silently keep one of them), local headers that
    // disagree with the central directory, overlapping entries: anything other readers could
    // interpret differently.
    zip.validate_header_consistency().map_err(zip_error)?;
    let mut files = Files::default();
    let mut total: u64 = 0;
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).map_err(zip_error)?;
        let name = file.name().map_err(zip_error)?.into_owned();
        if file.is_dir() {
            if profile.allows_directory(&name) {
                continue;
            }
            return Err(PluginError::UnexpectedFile { name });
        }
        if file.encrypted() {
            return Err(unsafe_entry(name, "encrypted"));
        }
        if file.is_symlink() {
            return Err(unsafe_entry(name, "a symbolic link"));
        }
        let entry = profile
            .classify(&name)
            .ok_or_else(|| PluginError::UnexpectedFile { name: name.clone() })?;
        let per_file = profile.entry_limit(&entry, limits);
        let remaining = limits.max_total_bytes.saturating_sub(total);
        let (limit, what) = if per_file <= remaining {
            (per_file, name.clone())
        } else {
            (remaining, "the unpacked package".to_owned())
        };
        let content = read_limited(&mut file, limit).map_err(|e| match e.kind() {
            io::ErrorKind::FileTooLarge => too_large(&what, limit),
            // Corrupt data or a CRC mismatch.
            _ => PluginError::InvalidArchive {
                reason: format!("{name}: {e}"),
            },
        })?;
        total += content.len() as u64;
        match entry {
            Entry::Theme => files.theme = Some(content),
            Entry::Manifest => files.manifest = Some(content),
            Entry::System => files.system = Some(content),
            Entry::Sheet => {
                files.sheets.insert(name, content);
            }
            Entry::Compendium => {
                files.compendia.insert(name, content);
            }
            Entry::TriggerTemplate => {
                files.triggers.insert(name, content);
            }
            Entry::Source => {
                files.sources.insert(name, content);
            }
            Entry::Asset { sha256, format } => {
                if hex_sha256(&content) != sha256 {
                    return Err(PluginError::HashMismatch { name });
                }
                if !format.matches(&content) {
                    return Err(PluginError::InvalidAsset {
                        name,
                        format: format.extension().to_owned(),
                    });
                }
                files.assets.insert(
                    sha256.clone(),
                    PackageAsset {
                        sha256,
                        format,
                        bytes: content,
                    },
                );
            }
        }
    }
    Ok(files)
}

fn unsafe_entry(name: String, reason: &str) -> PluginError {
    PluginError::UnsafeEntry {
        name,
        reason: reason.to_owned(),
    }
}

fn zip_error(e: zip::result::ZipError) -> PluginError {
    match e {
        zip::result::ZipError::Io(e) => PluginError::InvalidArchive {
            reason: e.to_string(),
        },
        other => PluginError::InvalidArchive {
            reason: other.to_string(),
        },
    }
}
