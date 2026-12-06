//! Explicit source-only packing followed by the one canonical structural inspector.
use super::{ExecutableInspection, InspectionLimits, inspect_executable_package};
use crate::PluginResult;
use crate::pack::{BoundedCursor, write_zip};
use std::path::Path;

/// Packs the fixed cooperative artifact tree; no source is executed or installed.
/// Returns inspection of exactly the archive bytes returned alongside it. See
/// `docs/plugin-executable-source.md` for link/race and resource boundaries.
pub fn pack_executable_directory(
    dir: &Path,
    limits: InspectionLimits,
) -> PluginResult<(ExecutableInspection, Vec<u8>)> {
    let mut files = super::directory::read_directory(dir, limits)?;
    let names = files.keys().cloned().collect::<Vec<_>>();
    let bytes = write_zip(
        BoundedCursor::new(limits.package.max_package_bytes),
        &names,
        Some(limits.package.max_package_bytes),
        |name| {
            files
                .remove(name)
                .ok_or_else(|| crate::PluginError::Internal {
                    reason: "source inventory changed during encoding".to_owned(),
                })
        },
    )?
    .into_inner();
    let inspected = inspect_executable_package(&bytes, limits)?;
    Ok((inspected, bytes))
}
