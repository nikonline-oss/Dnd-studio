#![allow(dead_code, clippy::unwrap_used)] // Shared by independently compiled integration suites.
use super::http::{Reply, serve_replies};
use ring::{
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair as _},
};
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};
use tokio::net::TcpListener;

pub fn key() -> (Ed25519KeyPair, Vec<u8>) {
    let document = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
    let pair = Ed25519KeyPair::from_pkcs8(document.as_ref()).unwrap();
    let public = pair.public_key().as_ref().to_vec();
    (pair, public)
}

pub fn package_bytes() -> Vec<u8> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/theme-midnight");
    dnd_plugin::pack_directory(&dir).unwrap()
}

pub struct Files {
    pub routes: BTreeMap<String, Vec<u8>>,
    pub hits: BTreeMap<String, AtomicUsize>,
}

pub fn signed_index(
    pair: &Ed25519KeyPair,
    package: &[u8],
    archive_url: &str,
) -> (Vec<u8>, Vec<u8>) {
    use sha2::{Digest as _, Sha256};
    let hash = dnd_plugin::signature::encode_hex(&Sha256::digest(package));
    let signature = dnd_plugin::signature::encode_hex(
        pair.sign(&dnd_plugin::signature::plugin_transcript(
            "theme-midnight",
            "0.0.1",
            &hash,
        ))
        .as_ref(),
    );
    let index = format!(
        r#"{{
  "format": 1,
  "key_id": "catalog-test",
  "generated_at": "2026-11-08T00:00:00Z",
  "plugins": [
    {{
      "id": "theme-midnight",
      "version": "0.0.1",
      "kind": "theme",
      "license": "MIT OR Apache-2.0",
      "app_compat": ">=0.0.1",
      "sha256": "{hash}",
      "archive_url": "{archive_url}",
      "signature": "{signature}",
      "revoked": false,
      "dependencies": {{}}
    }}
  ]
}}
"#
    );
    let index_signature = dnd_plugin::signature::encode_hex(
        pair.sign(&dnd_plugin::signature::index_transcript(index.as_bytes()))
            .as_ref(),
    );
    (index.into_bytes(), index_signature.into_bytes())
}

pub async fn serve(files: Arc<Files>, listener: TcpListener) -> String {
    serve_replies(listener, move |path| {
        if let Some(counter) = files.hits.get(path) {
            counter.fetch_add(1, Ordering::SeqCst);
        }
        files.routes.get(path).map_or_else(
            || {
                Reply::raw(
                    b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
                        .to_vec(),
                )
            },
            |body| Reply::ok(body),
        )
    })
    .await
}
