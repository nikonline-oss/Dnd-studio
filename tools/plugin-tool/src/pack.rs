//! Legacy declarative package writer command.

use std::path::Path;

use anyhow::{Context, Result};
use dnd_plugin::{PackageLimits, pack_directory};

pub(super) fn pack(args: &[String]) -> Result<()> {
    let (dir, out) = crate::pack_arguments::parse(args, "pack")?;
    let bytes = pack_directory(&dir).with_context(|| format!("packing {}", dir.display()))?;
    // Validate what was just packed: a package the app would refuse must not be produced.
    let package = dnd_plugin::read_package(&bytes, PackageLimits::default())
        .with_context(|| format!("validating the packed {}", dir.display()))?;
    let out = out.unwrap_or_else(|| {
        let name = format!(
            "{}-{}.dndplugin",
            package.manifest.id, package.manifest.version
        );
        dir.parent().unwrap_or(Path::new(".")).join(name)
    });
    std::fs::write(&out, &bytes).with_context(|| format!("writing {}", out.display()))?;
    println!(
        "{} ({} bytes, sha256 {})",
        out.display(),
        bytes.len(),
        package.sha256
    );
    Ok(())
}
