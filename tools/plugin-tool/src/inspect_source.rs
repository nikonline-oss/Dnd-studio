//! Read-only structural inspection of a source-profile archive, with a bounded JSON summary.

use std::path::Path;

use anyhow::{Context, Result, bail};
use dnd_plugin::inspection::{InspectionLimits, inspect_executable_package_file};

pub(super) fn run(args: &[String]) -> Result<()> {
    let [path] = args else {
        bail!("inspect-source needs exactly one .dndplugin file");
    };
    let path = Path::new(path);
    let inspected = inspect_executable_package_file(path, InspectionLimits::DEFAULT)
        .with_context(|| format!("inspecting {}", path.display()))?;
    println!("{}", crate::source_summary::summary(&inspected));
    Ok(())
}
