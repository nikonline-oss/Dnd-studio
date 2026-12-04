//! Legacy structural validation and its human-readable summary.

use std::path::Path;

use anyhow::{Context, Result, bail};
use dnd_plugin::{PackageLimits, PluginPackage, pack_directory, read_package_file};

pub(super) fn run(targets: &[String]) -> Result<()> {
    if targets.is_empty() {
        bail!("validate needs at least one directory or .dndplugin file");
    }
    let mut failed = 0;
    for target in targets {
        match validate(Path::new(target)) {
            Ok(package) => print_summary(&package, target),
            Err(error) => {
                failed += 1;
                eprintln!("{target}: invalid: {error:#}");
            }
        }
    }
    if failed > 0 {
        bail!("{failed} of {} packages are invalid", targets.len());
    }
    Ok(())
}

fn validate(path: &Path) -> Result<PluginPackage> {
    if path.is_dir() {
        let bytes = pack_directory(path).with_context(|| format!("packing {}", path.display()))?;
        return dnd_plugin::read_package(&bytes, PackageLimits::default())
            .with_context(|| format!("validating {}", path.display()));
    }
    read_package_file(path, PackageLimits::default())
        .map(|(package, _)| package)
        .with_context(|| format!("validating {}", path.display()))
}

fn print_summary(package: &PluginPackage, target: &str) {
    let manifest = &package.manifest;
    println!("{target}: ok");
    println!("  id:       {}", manifest.id);
    println!("  version:  {}", manifest.version);
    println!("  kind:     {}", manifest.kind.as_str());
    println!("  license:  {}", manifest.license);
    println!("  compat:   {}", manifest.app_compat);
    println!("  sha256:   {}", package.sha256);
    if package.system.is_some() {
        println!("  rules:    system plugin");
    }
    println!(
        "  files:    {} compendium(s), {} trigger template(s), {} asset(s)",
        package.compendia.len(),
        package.trigger_templates.len(),
        package.assets.len()
    );
    if !manifest.dependencies.is_empty() {
        let deps: Vec<_> = manifest
            .dependencies
            .iter()
            .map(|(id, range)| format!("{id} {range}"))
            .collect();
        println!("  depends:  {}", deps.join(", "));
    }
}
