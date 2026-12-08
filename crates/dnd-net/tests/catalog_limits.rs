//! Public HTTP scenarios with explicit byte budgets.
#![allow(clippy::unwrap_used)]
mod common;
use common::catalog::key;
use common::catalog_fixture::{FRAMINGS, Framing, fixture, framed, header_only, too_large};
use common::http::{Reply, serve_replies};
use dnd_net::{CatalogClient, CatalogLimits, NetError};
use std::{sync::atomic::Ordering, time::Duration};
use tokio::net::TcpListener;

#[tokio::test]
async fn exact_limits_accept_signed_index_signature_and_archive_in_all_framings() {
    for framing in FRAMINGS {
        let f = fixture(framing, |_, _| {}).await;
        let limits = CatalogLimits {
            max_index_bytes: f.documents.index.len() as u64,
            max_signature_bytes: f.documents.sig.len() as u64,
            max_package_bytes: f.documents.package.len() as u64,
        };
        let client = f.client(limits);
        let catalog = client.fetch().await.unwrap();
        let cache = tempfile::tempdir().unwrap();
        let entry = &catalog.plugins[0];
        assert_eq!(
            client.package_bytes(entry, cache.path()).await.unwrap(),
            f.documents.package
        );
        assert_eq!(
            client.package_bytes(entry, cache.path()).await.unwrap(),
            f.documents.package
        );
        assert_eq!(f.hits.load(Ordering::SeqCst), 1);
    }
}

#[tokio::test]
async fn declared_large_index_is_rejected_without_waiting_for_its_body() {
    let f = fixture(Framing::Length, |routes, _| {
        routes.insert("/index.json".into(), header_only(65));
    })
    .await;
    let client = f.client(CatalogLimits {
        max_index_bytes: 64,
        ..CatalogLimits::default()
    });
    too_large(
        tokio::time::timeout(Duration::from_secs(2), client.fetch())
            .await
            .unwrap()
            .unwrap_err(),
    );
}

#[tokio::test]
async fn actual_index_cap_is_enforced_without_a_length_header() {
    for framing in [Framing::Chunked, Framing::Close] {
        let f = fixture(framing, |routes, _| {
            routes.insert("/index.json".into(), framed(&[b'x'; 65], framing));
        })
        .await;
        too_large(
            f.client(CatalogLimits {
                max_index_bytes: 64,
                ..CatalogLimits::default()
            })
            .fetch()
            .await
            .unwrap_err(),
        );
    }
}

#[tokio::test]
async fn signature_cap_counts_raw_bytes_before_trim() {
    for framing in FRAMINGS {
        let f = fixture(framing, |routes, d| {
            let mut sig = d.sig.clone();
            sig.push(b'\n');
            routes.insert("/index.sig".into(), framed(&sig, framing));
        })
        .await;
        too_large(
            f.client(CatalogLimits {
                max_signature_bytes: 128,
                ..CatalogLimits::default()
            })
            .fetch()
            .await
            .unwrap_err(),
        );
    }
}

#[tokio::test]
async fn declared_large_signature_is_rejected_before_body_wait() {
    let f = fixture(Framing::Length, |routes, _| {
        routes.insert("/index.sig".into(), header_only(129));
    })
    .await;
    let client = f.client(CatalogLimits {
        max_signature_bytes: 128,
        ..CatalogLimits::default()
    });
    too_large(
        tokio::time::timeout(Duration::from_secs(2), client.fetch())
            .await
            .unwrap()
            .unwrap_err(),
    );
}

#[tokio::test]
async fn package_cap_plus_one_never_creates_a_cache_file() {
    for framing in FRAMINGS {
        let f = fixture(framing, |_, _| {}).await;
        let client = f.client(CatalogLimits {
            max_package_bytes: f.documents.package.len() as u64 - 1,
            ..CatalogLimits::default()
        });
        let catalog = client.fetch().await.unwrap();
        let cache = tempfile::tempdir().unwrap();
        too_large(
            client
                .package_bytes(&catalog.plugins[0], cache.path())
                .await
                .unwrap_err(),
        );
        assert_eq!(std::fs::read_dir(cache.path()).unwrap().count(), 0);
    }
}

#[tokio::test]
async fn declared_large_package_is_rejected_before_body_wait() {
    let f = fixture(Framing::Length, |routes, d| {
        routes.insert(
            "/theme.dndplugin".into(),
            header_only(d.package.len() as u64),
        );
    })
    .await;
    let client = f.client(CatalogLimits {
        max_package_bytes: f.documents.package.len() as u64 - 1,
        ..CatalogLimits::default()
    });
    let catalog = client.fetch().await.unwrap();
    let cache = tempfile::tempdir().unwrap();
    too_large(
        tokio::time::timeout(
            Duration::from_secs(2),
            client.package_bytes(&catalog.plugins[0], cache.path()),
        )
        .await
        .unwrap()
        .unwrap_err(),
    );
    assert_eq!(std::fs::read_dir(cache.path()).unwrap().count(), 0);
}

#[tokio::test]
async fn an_empty_index_with_zero_budget_is_not_an_oversize_error() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (pair, public) = key();
    let signature = dnd_plugin::signature::encode_hex(
        pair.sign(&dnd_plugin::signature::index_transcript(b""))
            .as_ref(),
    );
    let base = serve_replies(listener, move |path| {
        if path == "/index.sig" {
            Reply::ok(signature.as_bytes())
        } else {
            Reply::ok(b"")
        }
    })
    .await;
    let client = CatalogClient::new(&base, public)
        .unwrap()
        .with_limits(CatalogLimits {
            max_index_bytes: 0,
            ..CatalogLimits::default()
        });
    assert_eq!(client.fetch().await.unwrap_err().code(), "invalid_document");
}

#[tokio::test]
async fn zero_budget_refuses_nonempty_index_signature_and_package() {
    let f = fixture(Framing::Chunked, |_, _| {}).await;
    too_large(
        f.client(CatalogLimits {
            max_index_bytes: 0,
            ..CatalogLimits::default()
        })
        .fetch()
        .await
        .unwrap_err(),
    );
    too_large(
        f.client(CatalogLimits {
            max_signature_bytes: 0,
            ..CatalogLimits::default()
        })
        .fetch()
        .await
        .unwrap_err(),
    );
    let client = f.client(CatalogLimits {
        max_package_bytes: 0,
        ..CatalogLimits::default()
    });
    let catalog = client.fetch().await.unwrap();
    let cache = tempfile::tempdir().unwrap();
    too_large(
        client
            .package_bytes(&catalog.plugins[0], cache.path())
            .await
            .unwrap_err(),
    );
}

#[tokio::test]
async fn truncated_success_body_remains_a_transport_error() {
    let f = fixture(Framing::Length, |routes, _| {
        routes.insert(
            "/index.json".into(),
            Reply::raw(
                b"HTTP/1.1 200 OK\r\ncontent-length: 100\r\nconnection: close\r\n\r\nshort"
                    .to_vec(),
            ),
        );
    })
    .await;
    assert!(matches!(
        f.client(CatalogLimits::default())
            .fetch()
            .await
            .unwrap_err(),
        NetError::Transport(_)
    ));
}

#[tokio::test]
async fn non_success_status_is_preserved_before_body_size_checks() {
    let f = fixture(Framing::Length, |routes, _| {
        routes.insert(
            "/index.json".into(),
            Reply::raw(
                b"HTTP/1.1 404 Not Found\r\ncontent-length: 9999\r\nconnection: close\r\n\r\n"
                    .to_vec(),
            ),
        );
    })
    .await;
    assert!(
        matches!(f.client(CatalogLimits{max_index_bytes:1,..CatalogLimits::default()}).fetch().await.unwrap_err(),NetError::Http{status:404,ref code,..} if code=="catalog")
    );
}

#[tokio::test]
async fn default_client_enforces_all_three_caps_before_waiting_for_body() {
    for (route, size) in [
        ("/index.json", 16u64 * 1024 * 1024 + 1),
        ("/index.sig", 4097),
        ("/theme.dndplugin", 256u64 * 1024 * 1024 + 1),
    ] {
        let f = fixture(Framing::Length, |routes, _| {
            routes.insert(route.into(), header_only(size));
        })
        .await;
        let client = CatalogClient::new(&f.base, f.public.clone()).unwrap();
        let error = if route == "/theme.dndplugin" {
            let catalog = client.fetch().await.unwrap();
            let cache = tempfile::tempdir().unwrap();
            tokio::time::timeout(
                Duration::from_secs(2),
                client.package_bytes(&catalog.plugins[0], cache.path()),
            )
            .await
            .unwrap()
            .unwrap_err()
        } else {
            tokio::time::timeout(Duration::from_secs(2), client.fetch())
                .await
                .unwrap()
                .unwrap_err()
        };
        too_large(error);
    }
}

#[tokio::test]
async fn a_chunked_index_cannot_bypass_the_download_limit() {
    // Ported from origin/main: the cap must count received bytes, not a declared length.
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut request = [0; 4096];
        assert!(socket.read(&mut request).await.unwrap() > 0);
        socket
            .write_all(
                b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\nconnection: close\r\n\r\n",
            )
            .await
            .unwrap();
        let chunk = vec![b' '; 64 * 1024];
        for _ in 0..257 {
            if socket.write_all(b"10000\r\n").await.is_err()
                || socket.write_all(&chunk).await.is_err()
                || socket.write_all(b"\r\n").await.is_err()
            {
                return;
            }
        }
        let _ = socket.write_all(b"0\r\n\r\n").await;
    });
    let client = CatalogClient::new(&base, vec![0; 32])
        .unwrap()
        .with_limits(CatalogLimits {
            max_index_bytes: 1024 * 1024,
            ..CatalogLimits::default()
        });
    let error = client.fetch().await.unwrap_err();
    // This branch splits the code: an oversized body is `too_large`, while
    // `download_too_large` remains the cache-read variant.
    assert_eq!(error.code(), "too_large");
}
