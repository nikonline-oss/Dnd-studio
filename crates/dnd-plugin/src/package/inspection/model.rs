//! Data returned by structural inspection; none of these types is an execution grant.

use serde::Deserialize;

use crate::{Manifest, PackageLimits};

/// Recognized source-only package profile; the install loader still supports formats 1/2.
pub const EXECUTABLE_SOURCE_FORMAT: u32 = 3;
/// Structural API marker, not a claim that the corresponding runtime SDK is implemented.
pub const INSPECTION_API_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InspectionLimits {
    pub package: PackageLimits,
    /// Actual uncompressed bytes of each source module, independently of JSON/asset caps.
    pub max_source_bytes: u64,
}

impl InspectionLimits {
    pub const DEFAULT: Self = Self {
        package: PackageLimits::DEFAULT,
        max_source_bytes: 1024 * 1024,
    };
}

impl Default for InspectionLimits {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ExecutableManifest {
    /// Reused identity data, with its real format 3 preserved. Not install admission.
    #[serde(flatten)]
    pub metadata: Manifest,
    #[serde(rename = "apiVersion")]
    pub api_version: u32,
    pub permissions: PermissionRequests,
    pub entrypoints: Entrypoints,
}

/// This first profile accepts only three explicitly empty request lists.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct PermissionRequests {
    pub network: Vec<String>,
    pub storage: Vec<String>,
    pub rpc: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Entrypoints {
    pub server: String,
    pub client: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceModule {
    pub path: String,
    /// SHA-256 of exactly `source.as_bytes()`, including any BOM or original line endings.
    pub sha256: String,
    /// Valid UTF-8 only; JS syntax, imports and behavior have not been checked.
    pub source: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutableInspection {
    /// SHA-256 of the entire original ZIP, not reconstructed/normalized content.
    pub sha256: String,
    pub manifest: ExecutableManifest,
    pub server: SourceModule,
    pub client: Option<SourceModule>,
}
