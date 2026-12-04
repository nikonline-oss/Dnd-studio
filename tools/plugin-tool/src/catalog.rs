//! Signed catalog publishing command; package admission stays declarative.

use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use dnd_plugin::{PackageLimits, read_package_file};

use crate::published_at::published_at;
use crate::signing::signing_key;

pub(super) fn build_index(args: &[String]) -> Result<()> {
    let mut key: Option<PathBuf> = None;
    let mut base_url: Option<String> = None;
    let mut out: Option<PathBuf> = None;
    let mut packages: Vec<PathBuf> = Vec::new();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--key" => {
                index += 1;
                key = Some(PathBuf::from(
                    args.get(index).context("--key needs a file after it")?,
                ));
            }
            "--base-url" => {
                index += 1;
                base_url = Some(
                    args.get(index)
                        .context("--base-url needs a URL after it")?
                        .trim_end_matches('/')
                        .to_owned(),
                );
            }
            "--out" => {
                index += 1;
                out = Some(PathBuf::from(
                    args.get(index).context("--out needs a file after it")?,
                ));
            }
            other => packages.push(PathBuf::from(other)),
        }
        index += 1;
    }
    let key = signing_key(&key.context("index needs --key <pkcs8>")?)?;
    let base_url = base_url.context("index needs --base-url <url>")?;
    let out = out.unwrap_or_else(|| PathBuf::from("index.json"));
    if packages.is_empty() {
        bail!("index needs at least one .dndplugin file");
    }
    let mut entries = Vec::new();
    let mut seen: std::collections::BTreeMap<(String, String), String> =
        std::collections::BTreeMap::new();
    for path in &packages {
        let (package, _) = read_package_file(path, PackageLimits::default())
            .with_context(|| format!("reading {}", path.display()))?;
        let manifest = &package.manifest;
        let entry_key = (manifest.id.clone(), manifest.version.to_string());
        // An immutable version: the same id and version twice with different bytes is an error,
        // not an update (ADR-0006). The same file listed twice is simply one entry.
        match seen.get(&entry_key) {
            Some(hash) if *hash != package.sha256 => bail!(
                "{} {} is already published with another hash",
                manifest.id,
                manifest.version
            ),
            Some(_) => continue,
            None => {
                seen.insert(entry_key, package.sha256.clone());
            }
        }
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .context("a package file name must be valid UTF-8")?;
        let version = manifest.version.to_string();
        let transcript =
            dnd_plugin::signature::plugin_transcript(&manifest.id, &version, &package.sha256);
        let signature = dnd_plugin::signature::encode_hex(key.sign(&transcript).as_ref());
        entries.push(serde_json::json!({
            "id": manifest.id,
            "version": manifest.version,
            "kind": manifest.kind.as_str(),
            "license": manifest.license,
            "app_compat": manifest.app_compat,
            "sha256": package.sha256,
            "archive_url": format!("{base_url}/{file_name}"),
            "signature": signature,
            "revoked": false,
            "dependencies": manifest.dependencies,
        }));
    }
    entries.sort_by(|a, b| {
        let key = |entry: &serde_json::Value| {
            (
                entry["id"].as_str().unwrap_or_default().to_owned(),
                entry["version"].as_str().unwrap_or_default().to_owned(),
            )
        };
        key(a).cmp(&key(b))
    });
    let index = serde_json::json!({
        "format": 1,
        "key_id": "catalog",
        "generated_at": published_at(),
        "plugins": entries,
    });
    let mut bytes = serde_json::to_vec_pretty(&index)?;
    // A text file ends with a newline; the signature covers these exact bytes.
    bytes.push(b'\n');
    std::fs::write(&out, &bytes).with_context(|| format!("writing {}", out.display()))?;
    let signature = dnd_plugin::signature::encode_hex(
        key.sign(&dnd_plugin::signature::index_transcript(&bytes))
            .as_ref(),
    );
    let sig_path = out.with_extension("sig");
    std::fs::write(&sig_path, &signature)
        .with_context(|| format!("writing {}", sig_path.display()))?;
    println!(
        "{} ({} plugins) and {}",
        out.display(),
        index["plugins"].as_array().map_or(0, std::vec::Vec::len),
        sig_path.display()
    );
    Ok(())
}
