//! The catalog client against a real HTTP endpoint: signature first, cache second.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod common;
use common::catalog::{Files, key, package_bytes, serve, signed_index};
use dnd_net::{CatalogClient, cached_path};
use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};
use tokio::net::TcpListener;

#[tokio::test]
async fn a_signed_catalog_is_fetched_verified_and_cached() {
    let (pair, public) = key();
    let package = package_bytes();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let (index, index_signature) =
        signed_index(&pair, &package, &format!("{base}/theme.dndplugin"));
    let files = Arc::new(Files {
        routes: BTreeMap::from([
            ("/index.json".to_owned(), index.clone()),
            ("/index.sig".to_owned(), index_signature),
            ("/theme.dndplugin".to_owned(), package.clone()),
        ]),
        hits: BTreeMap::from([
            ("/index.json".to_owned(), AtomicUsize::new(0)),
            ("/theme.dndplugin".to_owned(), AtomicUsize::new(0)),
        ]),
    });
    serve(Arc::clone(&files), listener).await;

    let client = CatalogClient::new(&base, public.clone()).unwrap();
    let catalog = client.fetch().await.unwrap();
    assert_eq!(catalog.key_id, "catalog-test");
    let entry = catalog
        .installable("theme-midnight", &semver("0.0.1"))
        .unwrap();
    assert!(!entry.revoked);

    let cache = tempfile::tempdir().unwrap();
    let first = client.package_bytes(entry, cache.path()).await.unwrap();
    assert_eq!(
        dnd_plugin::read_package(&first, dnd_plugin::PackageLimits::default())
            .unwrap()
            .manifest
            .id,
        "theme-midnight"
    );
    assert!(cached_path(entry, cache.path()).exists());
    // The second call is served from the cache: the package URL is not requested again.
    let second = client.package_bytes(entry, cache.path()).await.unwrap();
    assert_eq!(first, second);
    assert_eq!(
        files.hits["/theme.dndplugin"].load(Ordering::SeqCst),
        1,
        "a verified cache entry is reused"
    );

    // A corrupted cache file is not trusted: it is downloaded again and replaced.
    let path = cached_path(entry, cache.path());
    std::fs::write(&path, b"corrupted").unwrap();
    let third = client.package_bytes(entry, cache.path()).await.unwrap();
    assert_eq!(third, first);
    assert_eq!(files.hits["/theme.dndplugin"].load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn a_tampered_index_is_refused() {
    let (pair, public) = key();
    let package = package_bytes();
    let (index, index_signature) =
        signed_index(&pair, &package, "http://example.invalid/theme.dndplugin");
    let tampered = String::from_utf8(index)
        .unwrap()
        .replace("MIT OR Apache-2.0", "proprietary");
    let files = Arc::new(Files {
        routes: BTreeMap::from([
            ("/index.json".to_owned(), tampered.into_bytes()),
            ("/index.sig".to_owned(), index_signature),
        ]),
        hits: BTreeMap::new(),
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = serve(files, listener).await;
    let client = CatalogClient::new(&base, public).unwrap();
    let error = client.fetch().await.unwrap_err();
    assert_eq!(error.code(), "signature_invalid");
}

#[tokio::test]
async fn a_wrong_key_never_yields_a_catalog() {
    let (pair, _) = key();
    let (_, other_public) = key();
    let package = package_bytes();
    let (index, index_signature) =
        signed_index(&pair, &package, "http://example.invalid/theme.dndplugin");
    let files = Arc::new(Files {
        routes: BTreeMap::from([
            ("/index.json".to_owned(), index),
            ("/index.sig".to_owned(), index_signature),
        ]),
        hits: BTreeMap::new(),
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = serve(files, listener).await;
    let client = CatalogClient::new(&base, other_public).unwrap();
    assert_eq!(
        client.fetch().await.unwrap_err().code(),
        "signature_invalid"
    );
}

#[tokio::test]
async fn a_missing_index_is_an_http_error() {
    let (listener, base) = {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        (listener, base)
    };
    serve(
        Arc::new(Files {
            routes: BTreeMap::new(),
            hits: BTreeMap::new(),
        }),
        listener,
    )
    .await;
    let client = CatalogClient::new(&base, vec![0; 32]).unwrap();
    let error = client.fetch().await.unwrap_err();
    assert!(matches!(error, dnd_net::NetError::Http { status: 404, .. }));
}

fn semver(text: &str) -> semver::Version {
    semver::Version::parse(text).unwrap()
}
