//! Explicit key generation and package signing (ADR-0060).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use dnd_plugin::{PackageLimits, read_package_file};
use ring::signature::KeyPair as _;

pub(super) fn keygen(args: &[String]) -> Result<()> {
    let mut out: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "-o" | "--out" => {
                index += 1;
                out = Some(PathBuf::from(
                    args.get(index).context("-o needs a file name after it")?,
                ));
            }
            other => bail!("unexpected argument {other:?}"),
        }
        index += 1;
    }
    let out = out.context("keygen needs -o <key.pkcs8>: the private key must not go to stdout")?;
    if out.exists() {
        bail!(
            "{} already exists; refusing to overwrite a signing key",
            out.display()
        );
    }
    let document =
        ring::signature::Ed25519KeyPair::generate_pkcs8(&ring::rand::SystemRandom::new())
            .map_err(|_| anyhow::anyhow!("the OS random source is unavailable"))?;
    std::fs::write(&out, document.as_ref())
        .with_context(|| format!("writing {}", out.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o600))?;
    }
    let pair = ring::signature::Ed25519KeyPair::from_pkcs8(document.as_ref())
        .map_err(|_| anyhow::anyhow!("the generated key does not parse"))?;
    println!("private key: {}", out.display());
    println!(
        "public key:  {}",
        dnd_plugin::signature::encode_hex(pair.public_key().as_ref())
    );
    println!("Keep the private key in CI secrets; the public key goes into the app's trust list.");
    Ok(())
}

pub(super) fn signing_key(path: &Path) -> Result<ring::signature::Ed25519KeyPair> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    ring::signature::Ed25519KeyPair::from_pkcs8(&bytes).map_err(|_| {
        anyhow::anyhow!(
            "{} is not an unencrypted Ed25519 PKCS#8 key",
            path.display()
        )
    })
}

pub(super) fn sign(args: &[String]) -> Result<()> {
    let mut key: Option<PathBuf> = None;
    let mut package: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--key" => {
                index += 1;
                key = Some(PathBuf::from(
                    args.get(index).context("--key needs a file after it")?,
                ));
            }
            "--package" => {
                index += 1;
                package = Some(PathBuf::from(
                    args.get(index).context("--package needs a file after it")?,
                ));
            }
            other => bail!("unexpected argument {other:?}"),
        }
        index += 1;
    }
    let key = signing_key(&key.context("sign needs --key <pkcs8>")?)?;
    let package = package.context("sign needs --package <file.dndplugin>")?;
    let (read, _) = read_package_file(&package, PackageLimits::default())
        .with_context(|| format!("reading {}", package.display()))?;
    let manifest = &read.manifest;
    let version = manifest.version.to_string();
    let transcript = dnd_plugin::signature::plugin_transcript(&manifest.id, &version, &read.sha256);
    let signature = dnd_plugin::signature::encode_hex(key.sign(&transcript).as_ref());
    println!(
        "{}",
        serde_json::json!({
            "id": manifest.id,
            "version": manifest.version,
            "sha256": read.sha256,
            "signature": signature,
        })
    );
    Ok(())
}
