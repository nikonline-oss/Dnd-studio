//! Reading an installed package into an [`AllowedSource`] (EV-1.5b).
//!
//! The campaign keeps each installed package at `assets/plugins/<archive sha256>.dndplugin`
//! (ADR-0023). This module turns that file into the source a run would execute, with the whole
//! identity chain verified: the file's own hash, the inspection hash, and the hash the installed
//! plugin recorded must all agree, and the intent's pin is checked separately by the caller.
//!
//! What it deliberately does **not** do: decide trust. The result carries
//! [`ExecutionTrust::UntrustedPackage`], which the host refuses until OS rights exist (EV-1.1b).
//! Everything up to that point is real, so enabling execution later is one reviewed condition,
//! not a new pipeline.

use std::path::Path;

use dnd_plugin::inspection::{InspectionLimits, inspect_executable_package_file};
use dnd_plugin_host::{AllowedSource, ExecutionTrust};

use crate::{RunError, error::RunErrorKind};

/// Where installed packages live inside a campaign folder.
pub const PLUGIN_DIR: &str = "assets/plugins";

/// Loads `plugin`'s installed archive from `campaign_folder` as a runnable source.
///
/// `archive_sha256` is the hash the campaign recorded when the plugin was installed; it selects
/// the file and must match what inspection sees.
pub fn load_installed(
    campaign_folder: &Path,
    plugin_id: &str,
    archive_sha256: &str,
    generation: u64,
) -> Result<AllowedSource, RunError> {
    let path = campaign_folder
        .join(PLUGIN_DIR)
        .join(format!("{archive_sha256}.dndplugin"));
    if !path.is_file() {
        return Err(RunError::package(
            RunErrorKind::PackageMissing,
            format!("{} is not present", path.display()),
        ));
    }

    let inspected = match inspect_executable_package_file(&path, InspectionLimits::DEFAULT) {
        Ok(inspected) => inspected,
        Err(error) => {
            // A format 1/2 archive is a valid package, just not an executable one. Asking the
            // declarative loader settles which of the two this file is, instead of guessing
            // from one error code: `missing_file` here would otherwise be ambiguous.
            return Err(
                match dnd_plugin::read_package_file(&path, dnd_plugin::PackageLimits::DEFAULT) {
                    Ok(_) => RunError::package(
                        RunErrorKind::PackageNotSource,
                        "the archive is a declarative package, not a source profile".to_owned(),
                    ),
                    Err(_) => RunError::package(
                        RunErrorKind::PackageInvalid,
                        format!("inspection refused the archive: {}", error.code()),
                    ),
                },
            );
        }
    };

    // The file name is the recorded hash, so a mismatch means the folder and the campaign
    // disagree. Refusing here keeps a swapped file from being read under another identity.
    if inspected.sha256 != archive_sha256 {
        return Err(RunError::package(
            RunErrorKind::PackageHashMismatch,
            format!(
                "the campaign recorded {archive_sha256}, the file hashes to {}",
                inspected.sha256
            ),
        ));
    }

    AllowedSource::installed_package(
        plugin_id,
        &inspected.server.source,
        archive_sha256,
        generation,
    )
    .map_err(|error| RunError::package(RunErrorKind::PackageInvalid, error.to_string()))
}

/// Whether a source came from a package rather than the build.
#[must_use]
pub fn is_package(source: &AllowedSource) -> bool {
    source.trust() == ExecutionTrust::UntrustedPackage
}
