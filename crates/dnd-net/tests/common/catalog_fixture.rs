#![allow(dead_code)] // Shared by independently compiled integration suites.
use super::catalog::{key, package_bytes, signed_index};
use super::http::{Reply, serve_replies};
use dnd_net::{CatalogClient, CatalogLimits, NetError};
use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::net::TcpListener;

#[derive(Clone, Copy)]
pub enum Framing {
    Length,
    Chunked,
    Close,
}
pub const FRAMINGS: [Framing; 3] = [Framing::Length, Framing::Chunked, Framing::Close];

pub fn framed(body: &[u8], framing: Framing) -> Reply {
    match framing {
        Framing::Length => Reply::ok(body),
        Framing::Close => {
            let mut wire = b"HTTP/1.1 200 OK\r\nconnection: close\r\n\r\n".to_vec();
            wire.extend_from_slice(body);
            Reply::raw(wire)
        }
        Framing::Chunked => {
            let mut wire =
                b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\nconnection: close\r\n\r\n"
                    .to_vec();
            for chunk in body.chunks(17) {
                wire.extend_from_slice(format!("{:x}\r\n", chunk.len()).as_bytes());
                wire.extend_from_slice(chunk);
                wire.extend_from_slice(b"\r\n");
            }
            wire.extend_from_slice(b"0\r\n\r\n");
            Reply::raw(wire)
        }
    }
}

pub struct Documents {
    pub index: Vec<u8>,
    pub sig: Vec<u8>,
    pub package: Vec<u8>,
}
pub struct Fixture {
    pub base: String,
    pub public: Vec<u8>,
    pub documents: Documents,
    pub hits: Arc<AtomicUsize>,
}
impl Fixture {
    pub fn client(&self, limits: CatalogLimits) -> CatalogClient {
        CatalogClient::new(&self.base, self.public.clone())
            .unwrap()
            .with_limits(limits)
    }
}
pub async fn fixture(
    framing: Framing,
    customize: impl FnOnce(&mut BTreeMap<String, Reply>, &Documents),
) -> Fixture {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let (pair, public) = key();
    let package = package_bytes();
    let (index, sig) = signed_index(&pair, &package, &format!("{base}/theme.dndplugin"));
    let documents = Documents {
        index,
        sig,
        package,
    };
    let mut routes = BTreeMap::from([
        ("/index.json".into(), framed(&documents.index, framing)),
        ("/index.sig".into(), framed(&documents.sig, framing)),
        (
            "/theme.dndplugin".into(),
            framed(&documents.package, framing),
        ),
    ]);
    customize(&mut routes, &documents);
    let hits = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&hits);
    serve_replies(listener, move |path| {
        if path == "/theme.dndplugin" {
            count.fetch_add(1, Ordering::SeqCst);
        }
        routes.get(path).cloned().unwrap_or_else(|| {
            Reply::raw(b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\n\r\n".to_vec())
        })
    })
    .await;
    Fixture {
        base,
        public,
        documents,
        hits,
    }
}
pub fn too_large(error: NetError) {
    assert_eq!(error.code(), "too_large");
}
pub fn header_only(size: u64) -> Reply {
    Reply {
        wire: format!("HTTP/1.1 200 OK\r\ncontent-length: {size}\r\nconnection: close\r\n\r\n")
            .into_bytes(),
        linger: Duration::from_secs(10),
    }
}
