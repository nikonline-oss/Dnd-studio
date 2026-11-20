//! Remote play façade over dnd-net transport and the shared offline sync machine.
//! Secrets, session bookkeeping, views, media and replica persistence have separate owners.
//!
//! `book`/`secrets` own saved access; `hosting` owns session creation and joining.
//! `connection` handles incoming messages and exposes the current `view`; `types` holds IPC DTOs.
//! `replica` owns replay and file replacement, while `sync::SyncMachine` owns phase transitions.
//! `media` and `plugins` own uploads/downloads; `history` reads paged data through dnd-net.

use std::sync::{Arc, Mutex as StdMutex};

use dnd_net::{Connection, HttpClient};
use dnd_protocol::{Role, UserId};

use view::View;

mod book;
mod connection;
mod history;
mod hosting;
mod media;
mod plugins;
mod replica;
mod secrets;
mod types;
mod view;

pub use book::{RemoteBook, RemoteEntry};
pub use hosting::{HostedSession, forget, host, join, sessions, token_for};
pub use replica::check_replica;
pub use secrets::{MemorySecrets, OsKeychain, Secrets};
pub use types::{RemoteEvent, RemoteInfo, RemoteStatus};

/// A connected session. Clones share the connection.
#[derive(Clone, Debug)]
pub struct RemoteSession {
    entry: RemoteEntry,
    user_id: UserId,
    role: Role,
    token: String,
    http: HttpClient,
    connection: Arc<Connection>,
    view: Arc<StdMutex<Option<View>>>,
    status: Arc<StdMutex<RemoteStatus>>,
    view_changed: Arc<tokio::sync::Notify>,
    /// What the GM's copy is doing relative to the session (ADR-0055). Only transitions here; the
    /// durable queue on disk is the truth it describes.
    sync: Arc<StdMutex<crate::sync::SyncMachine>>,
}
