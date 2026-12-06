//! Structural inspection of the experimental content source profile (format 3).
//!
//! No JS parse, compile, eval, import resolution, signature verification or execution grant.
//! The result cannot be silently converted into the declarative install DTO:
//!
//! ```compile_fail
//! fn install(inspected: dnd_plugin::inspection::ExecutableInspection) {
//!     let _ = inspected.to_dto();
//! }
//! ```

use std::collections::BTreeMap;
use std::path::Path;

use crate::error::{PluginError, PluginResult};

use super::archive::{ExtractionProfile, extract_with_profile};
use super::limits::read_file_bytes;
use super::names::MANIFEST_FILE;
use super::{check_package_size, hex_sha256};

mod directory;
mod manifest;
mod model;
mod packing;
mod strict_json;

pub use packing::pack_executable_directory;

pub use super::names::{CLIENT_MODULE, SERVER_MODULE};
pub(crate) use manifest::schema as manifest_schema;
pub use model::{
    EXECUTABLE_SOURCE_FORMAT, Entrypoints, ExecutableInspection, ExecutableManifest,
    INSPECTION_API_VERSION, InspectionLimits, PermissionRequests, SourceModule,
};

/// Reads one source-profile archive through the same bounded file ingress as the legacy loader.
/// The returned data is structural inspection, not install admission or signature evidence.
pub fn inspect_executable_package_file(
    path: &Path,
    limits: InspectionLimits,
) -> PluginResult<ExecutableInspection> {
    let bytes = read_file_bytes(path, limits.package.max_package_bytes)?;
    inspect_executable_package(&bytes, limits)
}

pub fn inspect_executable_package(
    bytes: &[u8],
    limits: InspectionLimits,
) -> PluginResult<ExecutableInspection> {
    check_package_size(bytes.len() as u64, limits.package.max_package_bytes)?;
    let sha256 = hex_sha256(bytes);
    let mut files = extract_with_profile(
        bytes,
        limits.package,
        ExtractionProfile::ExecutableSource {
            max_source_bytes: limits.max_source_bytes,
        },
    )?;
    let manifest_bytes = files
        .manifest
        .take()
        .ok_or_else(|| PluginError::MissingFile {
            name: MANIFEST_FILE.to_owned(),
        })?;
    let manifest = manifest::parse(&manifest_bytes)?;
    let server = take_source(&mut files.sources, SERVER_MODULE)?;
    let client = manifest
        .entrypoints
        .client
        .as_ref()
        .map(|_| take_source(&mut files.sources, CLIENT_MODULE))
        .transpose()?;
    if let Some(name) = files.sources.into_keys().next() {
        return Err(PluginError::UnexpectedFile { name });
    }
    Ok(ExecutableInspection {
        sha256,
        manifest,
        server,
        client,
    })
}

fn take_source(files: &mut BTreeMap<String, Vec<u8>>, name: &str) -> PluginResult<SourceModule> {
    let bytes = files.remove(name).ok_or_else(|| PluginError::MissingFile {
        name: name.to_owned(),
    })?;
    let sha256 = hex_sha256(&bytes);
    let source = String::from_utf8(bytes).map_err(|_| PluginError::InvalidDocument {
        file: name.to_owned(),
        reason: "source must be UTF-8".to_owned(),
    })?;
    Ok(SourceModule {
        path: name.to_owned(),
        sha256,
        source,
    })
}
