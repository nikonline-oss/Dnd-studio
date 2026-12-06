//! Structural summary shared by source inspection and explicit source packing.
use dnd_plugin::inspection::{ExecutableInspection, SourceModule};
use serde_json::{Value, json};

pub(super) fn summary(inspected: &ExecutableInspection) -> Value {
    let modules: Vec<_> = std::iter::once(&inspected.server)
        .chain(inspected.client.iter())
        .map(module_summary)
        .collect();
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
}

fn module_summary(module: &SourceModule) -> Value {
    json!({
        "path": module.path,
        "bytes": module.source.len(),
        "sha256": module.sha256
    })
}
