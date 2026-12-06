//! Creates a new inspect-only source artifact after all library validation succeeds.
use anyhow::{Context, Result};
use dnd_plugin::inspection::{InspectionLimits, pack_executable_directory};
use serde_json::json;
use std::fs::{self, OpenOptions};
use std::io::Write;

pub(super) fn run(args: &[String]) -> Result<()> {
    let (dir, out) = crate::pack_arguments::parse(args, "pack-source")?;
    // The library checks the original root before canonicalization can resolve a symlink.
    let (inspected, bytes) = pack_executable_directory(&dir, InspectionLimits::DEFAULT)
        .with_context(|| format!("packing source {}", dir.display()))?;
    let out = match out {
        Some(path) => path,
        None => dir
            .canonicalize()?
            .parent()
            .context("source root has no parent; specify -o")?
            .join(format!(
                "{}-{}.dndplugin",
                inspected.manifest.metadata.id, inspected.manifest.metadata.version
            )),
    };
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&out)
        .with_context(|| format!("creating new artifact {}", out.display()))?;
    if let Err(error) = file.write_all(&bytes).and_then(|()| file.flush()) {
        drop(file);
        // Cooperative destination: cleanup only the newly-created artifact, never an old output.
        let _ = fs::remove_file(&out);
        return Err(error).with_context(|| format!("writing artifact {}", out.display()));
    }
    let mut summary = crate::source_summary::summary(&inspected);
    summary["output_path"] = json!(out.to_string_lossy());
    println!("{summary}");
    Ok(())
}
