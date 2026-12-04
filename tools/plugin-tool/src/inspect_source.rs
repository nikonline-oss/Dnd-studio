//! Read-only structural inspection of a source-profile archive, with a bounded JSON summary.

use std::path::Path;

use anyhow::{Context, Result, bail};
use dnd_plugin::inspection::{InspectionLimits, SourceModule, inspect_executable_package_file};
use serde_json::{Value, json};

pub(super) fn run(args: &[String]) -> Result<()> {
    let [path] = args else {
        bail!("inspect-source needs exactly one .dndplugin file");
    };
    let path = Path::new(path);
    let inspected = inspect_executable_package_file(path, InspectionLimits::DEFAULT)
        .with_context(|| format!("inspecting {}", path.display()))?;
    let modules: Vec<_> = std::iter::once(&inspected.server)
        .chain(inspected.client.iter())
        .map(module_summary)
        .collect();
    println!(
        "{}",
        json!({
            "summary_format": 1,
            "structural_only": true,
            "install_supported": false,
            "executed": false,
            "trust_verified": false,
            "package_format": inspected.manifest.metadata.format,
            "api_version": inspected.manifest.api_version,
            "id": inspected.manifest.metadata.id,
            "version": inspected.manifest.metadata.version,
            "sha256": inspected.sha256,
            "modules": modules
        })
    );
    Ok(())
}

fn module_summary(module: &SourceModule) -> Value {
    json!({
        "path": module.path,
        "bytes": module.source.len(),
        "sha256": module.sha256
    })
}
