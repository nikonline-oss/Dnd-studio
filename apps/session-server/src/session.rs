//! Public session handle and contracts. One task owns the authoritative engine.
//! Commands, lifecycle, execution, queries, replay, expiry and package/archive I/O have separate owners.
//! `audience` is the pure personal projection shared by live WebSocket delivery and replay.

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicUsize};
use std::time::Duration;

use dnd_game_core::Actor;
use dnd_protocol::{Role, SessionId, UserDto, UserId};
use tokio::sync::{broadcast, mpsc, watch};

pub use audience::Broadcast;
pub(crate) use audience::personal_events;
use commands::Command;

mod archive;
mod audience;
mod commands;
mod execution;
mod expiry;
mod handle;
mod lifecycle;
mod plugins;
mod queries;
mod replay;
mod runtime;

/// Close reason: the session is over for good (stopped by the GM, expired).
pub const SESSION_CLOSED: &str = "session_closed";
/// Close reason: the server is going down; clients reconnect.
pub const SERVER_RESTART: &str = "server_restart";

/// How far back a reconnect may be served from the event log instead of a snapshot (ADR-0053).
/// The checkpoint that makes this cheap is refreshed only once the window has grown past this
/// many events, so a clone is paid once per window rather than once per command.
pub const DELTA_WINDOW: i64 = 4096;

/// How often the session looks for a new real-time deadline when none is scheduled (ADR-0056).
pub const DEADLINE_POLL: Duration = Duration::from_secs(1);

/// Beyond this the replayed delta is larger than the snapshot it replaces (measured, see
/// `docs/perf-baseline.md`), so the recipient gets the snapshot instead (ADR-0053).
pub const MAX_DELTA_BYTES: usize = 128 * 1024;

/// Commands to a session task. Cheap to clone.
#[derive(Clone, Debug)]
pub struct SessionHandle {
    pub id: SessionId,
    /// The campaign's GM (the user who created it), whom the GM key logs in as.
    pub gm: UserDto,
    pub name: String,
    tx: mpsc::Sender<Command>,
    events: broadcast::Sender<Arc<Broadcast>>,
    /// Why the session task ended, once it has.
    closed: watch::Receiver<Option<&'static str>>,
    connections: Arc<AtomicUsize>,
    last_activity: Arc<AtomicI64>,
}

/// The session task is gone (stopped or failed).
#[derive(Debug, thiserror::Error)]
#[error("the session has ended")]
pub struct SessionGone;

/// See [`SessionHandle::connected`].
#[derive(Debug)]
pub struct ConnectionGuard {
    connections: Arc<AtomicUsize>,
    last_activity: Arc<AtomicI64>,
}

/// A participant's identity in the campaign.
#[must_use]
pub fn actor(user_id: UserId, role: Role) -> Actor {
    Actor { user_id, role }
}
