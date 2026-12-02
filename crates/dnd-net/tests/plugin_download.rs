//! Public session package download keeps caller policy while reusing the bounded reader.
#![allow(clippy::unwrap_used)]
mod common;

use common::http::{Reply, serve_replies};
use dnd_net::{HttpClient, NetError};
use dnd_protocol::SessionId;
use sha2::{Digest, Sha256};
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::net::TcpListener;

async fn endpoint(reply: Reply) -> (HttpClient, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let hits = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&hits);
    let base = serve_replies(listener, move |_| {
        count.fetch_add(1, Ordering::SeqCst);
        reply.clone()
    })
    .await;
    (HttpClient::new(&base).unwrap(), hits)
}
fn session() -> SessionId {
    SessionId(uuid::Uuid::now_v7())
}
fn hash(bytes: &[u8]) -> String {
    dnd_plugin::signature::encode_hex(&Sha256::digest(bytes))
}

#[tokio::test]
async fn a_valid_package_body_is_returned_after_hash_verification() {
    let body = b"signed elsewhere, checked here by content hash";
    let (client, hits) = endpoint(Reply::ok(body)).await;
    assert_eq!(
        client
            .plugin_package(session(), "token", &hash(body))
            .await
            .unwrap(),
        body
    );
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn an_invalid_hash_is_rejected_before_request() {
    let (client, hits) = endpoint(Reply::ok(b"unused")).await;
    let error = client
        .plugin_package(session(), "token", "INVALID")
        .await
        .unwrap_err();
    assert_eq!(error, NetError::Protocol("invalid plugin hash".into()));
    assert_eq!(hits.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn hash_mismatch_keeps_the_existing_protocol_error() {
    let (client, _) = endpoint(Reply::ok(b"wrong contents")).await;
    assert_eq!(
        client
            .plugin_package(session(), "token", &"0".repeat(64))
            .await
            .unwrap_err(),
        NetError::Protocol("plugin package hash mismatch".into())
    );
}

#[tokio::test]
async fn a_large_declared_package_is_rejected_without_waiting_for_body() {
    let reply = Reply {
        wire: format!(
            "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
            256u64 * 1024 * 1024 + 1
        )
        .into_bytes(),
        linger: Duration::from_secs(10),
    };
    let (client, _) = endpoint(reply).await;
    let error = tokio::time::timeout(
        Duration::from_secs(2),
        client.plugin_package(session(), "token", &"0".repeat(64)),
    )
    .await
    .unwrap()
    .unwrap_err();
    assert_eq!(
        error,
        NetError::Protocol("plugin package is too large".into())
    );
}

#[tokio::test]
async fn session_http_errors_are_still_decoded_by_the_existing_status_policy() {
    let body = r#"{"code":"not_installed","message":"not installed"}"#;
    let wire = format!(
        "HTTP/1.1 404 Not Found\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    let (client, _) = endpoint(Reply::raw(wire.into_bytes())).await;
    assert!(
        matches!(client.plugin_package(session(),"token",&"0".repeat(64)).await.unwrap_err(),NetError::Http{status:404,ref code,ref message} if code=="not_installed"&&message=="not installed")
    );
}

#[tokio::test]
async fn truncated_session_body_is_transport_error_before_hash_check() {
    let (client, _) = endpoint(Reply::raw(
        b"HTTP/1.1 200 OK\r\ncontent-length: 100\r\nconnection: close\r\n\r\nshort".to_vec(),
    ))
    .await;
    assert!(matches!(
        client
            .plugin_package(session(), "token", &hash(b"short"))
            .await
            .unwrap_err(),
        NetError::Transport(_)
    ));
}
