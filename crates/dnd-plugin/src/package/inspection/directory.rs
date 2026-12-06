//! Bounded ingress for a cooperative fixed source-artifact tree, not an OS sandbox.
use super::super::limits::{io_or_too_large, read_limited, too_large};
use super::super::names::classify_executable_source;
use super::{InspectionLimits, MANIFEST_FILE};
use crate::{PluginError, PluginResult};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

pub(super) fn read_directory(
    dir: &Path,
    limits: InspectionLimits,
) -> PluginResult<BTreeMap<String, Vec<u8>>> {
    // Drop trailing separators/current-directory components without resolving symbolic links.
    let normalized: PathBuf = dir.components().collect();
    let dir = normalized.as_path();
    if !fs::symlink_metadata(dir)?.is_dir() {
        return Err(unsafe_entry(".", "source root must be a regular directory"));
    }
    let mut names = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let kind = entry.file_type()?;
        if name == "modules" {
            if !kind.is_dir() {
                return Err(unsafe_entry(&name, "modules must be a regular directory"));
            }
            for entry in fs::read_dir(entry.path())? {
                let entry = entry?;
                let name = format!("modules/{}", entry.file_name().to_string_lossy());
                if !entry.file_type()?.is_file() {
                    return Err(unsafe_entry(&name, "source must be a regular file"));
                }
                if classify_executable_source(&name).is_none() {
                    return Err(PluginError::UnexpectedFile { name });
                }
                names.push(name);
            }
        } else {
            if !kind.is_file() {
                return Err(unsafe_entry(&name, "artifact entry must be a regular file"));
            }
            if name != MANIFEST_FILE {
                return Err(PluginError::UnexpectedFile { name });
            }
            names.push(name);
        }
    }
    names.sort();
    if names.len() > limits.package.max_entries {
        return Err(too_large(
            "package entries",
            limits.package.max_entries as u64,
        ));
    }
    let mut files = BTreeMap::new();
    let mut remaining = limits.package.max_total_bytes;
    for name in names {
        // The second path check rejects observable replacement links before open. Races with a
        // hostile external writer remain outside this cooperative-tree contract.
        let path = dir.join(&name);
        if !fs::symlink_metadata(&path)?.is_file() {
            return Err(unsafe_entry(&name, "source must be a regular file"));
        }
        let file = File::open(path)?;
        let metadata = file.metadata()?;
        if !metadata.is_file() {
            return Err(unsafe_entry(&name, "opened source must be a regular file"));
        }
        let per_file = if name == MANIFEST_FILE {
            limits.package.max_json_bytes
        } else {
            limits.max_source_bytes
        };
        let cap = per_file.min(remaining);
        let (what, reported_limit) = if remaining < per_file {
            ("total uncompressed bytes", limits.package.max_total_bytes)
        } else {
            (name.as_str(), per_file)
        };
        if metadata.len() > cap {
            return Err(too_large(what, reported_limit));
        }
        let bytes =
            read_limited(file, cap).map_err(|e| io_or_too_large(e, what, reported_limit))?;
        remaining -= bytes.len() as u64;
        files.insert(name, bytes);
    }
    Ok(files)
}

fn unsafe_entry(name: &str, reason: &str) -> PluginError {
    PluginError::UnsafeEntry {
        name: name.to_owned(),
        reason: reason.to_owned(),
    }
}
