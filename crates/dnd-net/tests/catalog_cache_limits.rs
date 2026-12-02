//! Catalog cache bounds, fallback and verified replacement through the public API.
#![allow(clippy::unwrap_used)]
mod common;
use common::catalog_fixture::{Framing, fixture, too_large};
use common::http::Reply;
use dnd_net::{CatalogLimits, cached_path};
use std::sync::atomic::Ordering;

#[tokio::test]
async fn oversized_cache_is_a_miss_and_verified_download_replaces_it() {
    let f = fixture(Framing::Length, |_, _| {}).await;
    let client = f.client(CatalogLimits {
        max_package_bytes: f.documents.package.len() as u64,
        ..CatalogLimits::default()
    });
    let catalog = client.fetch().await.unwrap();
    let cache = tempfile::tempdir().unwrap();
    let path = cached_path(&catalog.plugins[0], cache.path());
    std::fs::File::create(&path)
        .unwrap()
        .set_len(f.documents.package.len() as u64 + 1)
        .unwrap();
    assert_eq!(
        client
            .package_bytes(&catalog.plugins[0], cache.path())
            .await
            .unwrap(),
        f.documents.package
    );
    assert_eq!(std::fs::read(path).unwrap(), f.documents.package);
    assert_eq!(f.hits.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn invalid_download_preserves_the_previous_cache_and_creates_no_partial() {
    let f = fixture(Framing::Length, |routes, _| {
        routes.insert("/theme.dndplugin".into(), Reply::ok(b"bad"));
    })
    .await;
    let client = f.client(CatalogLimits::default());
    let catalog = client.fetch().await.unwrap();
    let cache = tempfile::tempdir().unwrap();
    let path = cached_path(&catalog.plugins[0], cache.path());
    std::fs::write(&path, b"old-corrupt-cache").unwrap();
    assert_eq!(
        client
            .package_bytes(&catalog.plugins[0], cache.path())
            .await
            .unwrap_err()
            .code(),
        "hash_mismatch"
    );
    assert_eq!(std::fs::read(&path).unwrap(), b"old-corrupt-cache");
    assert!(!path.with_extension("partial").exists());
}

#[tokio::test]
async fn oversized_download_preserves_the_previous_cache() {
    let f = fixture(Framing::Chunked, |_, _| {}).await;
    let client = f.client(CatalogLimits {
        max_package_bytes: f.documents.package.len() as u64 - 1,
        ..CatalogLimits::default()
    });
    let catalog = client.fetch().await.unwrap();
    let cache = tempfile::tempdir().unwrap();
    let path = cached_path(&catalog.plugins[0], cache.path());
    std::fs::write(&path, b"old-cache").unwrap();
    too_large(
        client
            .package_bytes(&catalog.plugins[0], cache.path())
            .await
            .unwrap_err(),
    );
    assert_eq!(std::fs::read(&path).unwrap(), b"old-cache");
    assert!(!path.with_extension("partial").exists());
}

#[tokio::test]
async fn very_large_configured_caps_do_not_overflow_network_or_cache_reads() {
    let f = fixture(Framing::Chunked, |_, _| {}).await;
    let client = f.client(CatalogLimits {
        max_index_bytes: u64::MAX,
        max_signature_bytes: u64::MAX,
        max_package_bytes: u64::MAX,
    });
    let catalog = client.fetch().await.unwrap();
    let cache = tempfile::tempdir().unwrap();
    assert_eq!(
        client
            .package_bytes(&catalog.plugins[0], cache.path())
            .await
            .unwrap(),
        f.documents.package
    );
    assert_eq!(
        client
            .package_bytes(&catalog.plugins[0], cache.path())
            .await
            .unwrap(),
        f.documents.package
    );
    assert_eq!(f.hits.load(Ordering::SeqCst), 1);
}
