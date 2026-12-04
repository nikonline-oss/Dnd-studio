//! Explicit package verification. A valid signature under a supplied key is not a grant.

use crate::error::{PluginError, PluginResult};
use crate::inspection::{ExecutableInspection, InspectionLimits, inspect_executable_package};
use crate::model::Manifest;
use crate::package::{PackageLimits, PluginPackage, check_package_size, read_package};
use crate::signature;

use super::CatalogEntry;

impl CatalogEntry {
    /// Verifies hash and signature before parsing a declarative package, preserving legacy order.
    pub fn verify_package(&self, bytes: &[u8], public_key: &[u8]) -> PluginResult<PluginPackage> {
        self.verify_archive_signature(bytes, public_key)?;
        let package = read_package(bytes, PackageLimits::default())?;
        self.check_manifest_identity(&package.manifest)?;
        Ok(package)
    }

    /// Size cap → hash → signature → source-profile inspector → id/version → kind.
    ///
    /// Returns ordinary inspection data, not catalog membership, key trust or execution rights.
    /// Revoked entries remain inspectable for diagnostics; installation eligibility is separate.
    /// License, app compatibility and resolved dependencies are not compared to the index.
    pub fn verify_source_package(
        &self,
        bytes: &[u8],
        public_key: &[u8],
        limits: InspectionLimits,
    ) -> PluginResult<ExecutableInspection> {
        check_package_size(bytes.len() as u64, limits.package.max_package_bytes)?;
        self.verify_archive_signature(bytes, public_key)?;
        let inspected = inspect_executable_package(bytes, limits)?;
        self.check_manifest_identity(&inspected.manifest.metadata)?;
        if inspected.manifest.metadata.kind != self.kind {
            return Err(PluginError::InvalidManifest {
                reason: format!(
                    "the index lists kind {}, the package says {}",
                    self.kind.as_str(),
                    inspected.manifest.metadata.kind.as_str()
                ),
            });
        }
        Ok(inspected)
    }

    fn verify_archive_signature(&self, bytes: &[u8], public_key: &[u8]) -> PluginResult<()> {
        use sha2::{Digest as _, Sha256};
        let hash = signature::encode_hex(&Sha256::digest(bytes));
        if hash != self.sha256 {
            return Err(PluginError::HashMismatch {
                name: self.archive_url.clone(),
            });
        }
        signature::verify_plugin(
            public_key,
            &self.id,
            &self.version.to_string(),
            &self.sha256,
            &self.signature,
        )
    }

    fn check_manifest_identity(&self, manifest: &Manifest) -> PluginResult<()> {
        if manifest.id != self.id || manifest.version != self.version {
            return Err(PluginError::InvalidManifest {
                reason: format!(
                    "the index lists {} {}, the package says {} {}",
                    self.id, self.version, manifest.id, manifest.version
                ),
            });
        }
        Ok(())
    }
}
