#![allow(dead_code)] // Shared by independently compiled integration suites.
use std::{sync::Arc, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

#[derive(Clone)]
pub struct Reply {
    pub wire: Vec<u8>,
    pub linger: Duration,
}

impl Reply {
    pub fn raw(wire: impl Into<Vec<u8>>) -> Self {
        Self {
            wire: wire.into(),
            linger: Duration::ZERO,
        }
    }

    pub fn ok(body: &[u8]) -> Self {
        let mut wire = format!(
            "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
            body.len()
        )
        .into_bytes();
        wire.extend_from_slice(body);
        Self::raw(wire)
    }
}

/// One bounded request per connection. Replies can intentionally violate body framing.
pub async fn serve_replies(
    listener: TcpListener,
    reply: impl Fn(&str) -> Reply + Send + Sync + 'static,
) -> String {
    let base = format!("http://{}", listener.local_addr().unwrap());
    let reply = Arc::new(reply);
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            let reply = Arc::clone(&reply);
            tokio::spawn(async move {
                let mut request = Vec::new();
                let mut buffer = [0; 1024];
                while !request.windows(4).any(|w| w == b"\r\n\r\n") && request.len() < 4096 {
                    let n = socket.read(&mut buffer).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    request.extend_from_slice(&buffer[..n]);
                }
                let text = String::from_utf8_lossy(&request);
                let path = text.split_whitespace().nth(1).unwrap_or("/");
                let response = reply(path);
                let _ = socket.write_all(&response.wire).await;
                if !response.linger.is_zero() {
                    tokio::time::sleep(response.linger).await;
                }
            });
        }
    });
    base
}
