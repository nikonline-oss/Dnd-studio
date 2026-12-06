//! Explicit source3 authoring signature; no catalog admission or execution authority.

use anyhow::{Context, Result};
use dnd_plugin::inspection::{InspectionLimits, inspect_executable_package_file};

use crate::{package_signature, signing::signing_key, signing_arguments};

pub(super) fn run(args: &[String]) -> Result<()> {
    let paths = signing_arguments::parse(args)?;
    let key = signing_key(&paths.key.context("sign-source needs --key <pkcs8>")?)?;
    let package = paths
        .package
        .context("sign-source needs --package <file.dndplugin>")?;
    let inspected = inspect_executable_package_file(&package, InspectionLimits::DEFAULT)
        .with_context(|| format!("inspecting {}", package.display()))?;
    println!(
        "{}",
        package_signature::record(&key, &inspected.manifest.metadata, &inspected.sha256)
    );
    Ok(())
}
