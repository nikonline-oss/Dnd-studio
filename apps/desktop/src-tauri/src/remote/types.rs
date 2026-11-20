//! Types for remote play.

use dnd_net::Status;
use dnd_protocol::{EventBatch, Role, SessionId, Snapshot};
use serde::{Deserialize, Serialize};

/// Connection state for the status bar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RemoteStatus {
    Connecting,
    Online,
    Reconnecting {
        attempt: u32,
        #[specta(type = specta_typescript::Number)]
        retry_in_ms: u64,
    },
    Closed {
        reason: String,
    },
}

impl From<&Status> for RemoteStatus {
    fn from(s: &Status) -> Self {
        match s {
            Status::Connecting => Self::Connecting,
            Status::Online => Self::Online,
            Status::Reconnecting { attempt, retry_in } => Self::Reconnecting {
                attempt: *attempt,
                retry_in_ms: u64::try_from(retry_in.as_millis()).unwrap_or(u64::MAX),
            },
            Status::Closed { reason } => Self::Closed {
                reason: reason.clone(),
            },
        }
    }
}

/// The connected session, for the status bar and the hosting screen.
#[derive(Clone, Debug, Serialize, Deserialize, specta::Type)]
pub struct RemoteInfo {
    pub server: String,
    pub session_id: SessionId,
    pub session_name: String,
    pub role: Role,
    pub hosted: bool,
    pub status: RemoteStatus,
}

/// What the session sends the UI.
#[derive(Debug)]
pub enum RemoteEvent {
    Snapshot(Box<Snapshot>),
    Events(EventBatch),
    Status(RemoteStatus),
}
