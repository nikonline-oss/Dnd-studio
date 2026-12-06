//! The existing ADR-0060 package transcript and detached authoring record.

use dnd_plugin::{Manifest, signature};
use ring::signature::Ed25519KeyPair;

pub(super) fn sign(key: &Ed25519KeyPair, id: &str, version: &str, sha256: &str) -> String {
    let transcript = signature::plugin_transcript(id, version, sha256);
    signature::encode_hex(key.sign(&transcript).as_ref())
}

pub(super) fn record(key: &Ed25519KeyPair, manifest: &Manifest, sha256: &str) -> serde_json::Value {
    let version = manifest.version.to_string();
    let signature = sign(key, &manifest.id, &version, sha256);
    serde_json::json!({
        "id": manifest.id,
        "version": manifest.version,
        "sha256": sha256,
        "signature": signature,
    })
}
