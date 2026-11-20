//! Connection for remote play.

use std::sync::{Arc, Mutex as StdMutex};

use dnd_game_core::GameState;
use dnd_net::{ConnectOptions, Connection, HttpClient, Incoming, NetError};
use dnd_protocol::{IntentEnvelope, IntentOutcome, Role, Snapshot};

use tokio::sync::mpsc;

use crate::error::{IpcError, IpcErrorKind};
use crate::local_server::CampaignInfo;

use super::{RemoteEntry, RemoteEvent, RemoteInfo, RemoteSession, RemoteStatus};

use super::view::{View, apply};

impl From<NetError> for IpcError {
    fn from(e: NetError) -> Self {
        let message = e.to_string();
        match e {
            NetError::Protocol(_) => {
                tracing::error!(error = %message, "session server protocol error");
                Self::internal("protocol_error", message)
            }
            other => Self::new(IpcErrorKind::User, other.code(), message),
        }
    }
}

impl RemoteSession {
    /// Connects with `token`; everything the server sends reaches `on_event` (in order).
    pub fn connect(
        entry: RemoteEntry,
        token: String,
        options: ConnectOptions,
        on_event: impl Fn(RemoteEvent) + Send + 'static,
    ) -> Result<Self, IpcError> {
        let role = entry.role.unwrap_or(Role::Player);
        let user_id = entry
            .user_id
            .ok_or_else(|| IpcError::internal("no_user", "the session entry has no user"))?;
        let http = HttpClient::new(&entry.server)?;
        let (tx, mut rx) = mpsc::unbounded_channel();
        let connection = Arc::new(Connection::open(
            &entry.server,
            entry.session_id,
            &token,
            options,
            tx,
        )?);
        let view: Arc<StdMutex<Option<View>>> = Arc::default();
        let status = Arc::new(StdMutex::new(RemoteStatus::Connecting));
        let view_changed = Arc::new(tokio::sync::Notify::new());
        let changed = Arc::clone(&view_changed);
        let sync: Arc<StdMutex<crate::sync::SyncMachine>> = Arc::default();
        let sync_w = Arc::clone(&sync);
        let (view_w, status_w, conn) = (view.clone(), status.clone(), Arc::downgrade(&connection));
        tokio::spawn(async move {
            while let Some(incoming) = rx.recv().await {
                match incoming {
                    Incoming::Snapshot(snapshot) => {
                        if let Ok(mut view) = view_w.lock() {
                            if let Some(view) = view.as_mut() {
                                view.replace_snapshot(&snapshot);
                            } else {
                                *view = Some(View::from_snapshot(&snapshot));
                            }
                        }
                        changed.notify_waiters();
                        on_event(RemoteEvent::Snapshot(snapshot));
                    }
                    Incoming::Events(batch) => {
                        let gap = view_w.lock().map_or(true, |mut view| match view.as_mut() {
                            Some(view) => apply(view, &batch),
                            None => true,
                        });
                        if gap && let Some(conn) = conn.upgrade() {
                            conn.resync();
                        }
                        changed.notify_waiters();
                        on_event(RemoteEvent::Events(batch));
                    }
                    Incoming::Status(s) => {
                        let s = RemoteStatus::from(&s);
                        if let Ok(mut status) = status_w.lock() {
                            *status = s.clone();
                        }
                        if let Ok(mut machine) = sync_w.lock() {
                            match &s {
                                RemoteStatus::Reconnecting { attempt, .. } => {
                                    machine.lost(*attempt);
                                }
                                RemoteStatus::Closed { .. } => machine.closed(),
                                // Connecting and Online are intermediate here: replay decides
                                // between Replaying and Synced once the queue length is known.
                                RemoteStatus::Connecting | RemoteStatus::Online => {}
                            }
                        }
                        changed.notify_waiters();
                        on_event(RemoteEvent::Status(s));
                    }
                }
            }
        });
        Ok(Self {
            entry,
            user_id,
            role,
            token,
            http,
            connection,
            view,
            status,
            view_changed,
            sync,
        })
    }

    /// Applies one transition without holding the lock across an await.
    pub(super) fn set_sync(&self, transition: impl FnOnce(&mut crate::sync::SyncMachine)) {
        if let Ok(mut machine) = self.sync.lock() {
            transition(&mut machine);
        }
    }

    /// The synchronization phase of the GM's copy (ADR-0055).
    #[must_use]
    pub fn sync_phase(&self) -> crate::sync::SyncPhase {
        self.sync
            .lock()
            .map_or(crate::sync::SyncPhase::Offline, |machine| machine.phase())
    }

    /// The session as the UI's "campaign". `path` is unique per server and session (the UI keys
    /// per-campaign settings with it).
    #[must_use]
    pub fn campaign_info(&self) -> CampaignInfo {
        CampaignInfo {
            name: self.entry.session_name.clone(),
            path: format!("{}/sessions/{}", self.entry.server, self.entry.session_id),
            user_id: self.user_id,
            role: self.role,
        }
    }

    #[must_use]
    pub fn info(&self) -> RemoteInfo {
        RemoteInfo {
            server: self.entry.server.clone(),
            session_id: self.entry.session_id,
            session_name: self.entry.session_name.clone(),
            role: self.role,
            hosted: self.entry.hosted,
            status: self.status(),
        }
    }

    /// Whether this client may treat the character's sheet as fully known (ADR-0054): GM roles
    /// always, a player for their own character, a spectator for none.
    #[must_use]
    pub fn sheet_authority(
        &self,
        character: Option<dnd_protocol::CharacterId>,
    ) -> crate::plugins::SheetAuthority {
        use dnd_protocol::Role;
        if matches!(self.role, Role::Gm | Role::CoGm) {
            return crate::plugins::SheetAuthority::Full;
        }
        if self.role != Role::Player {
            return crate::plugins::SheetAuthority::Partial;
        }
        self.with_state(|state| {
            character
                .and_then(|id| state.characters.get(&id))
                .is_some_and(|c| c.owner == Some(self.user_id))
        })
        .filter(|own| *own)
        .map_or(crate::plugins::SheetAuthority::Partial, |_| {
            crate::plugins::SheetAuthority::Full
        })
    }

    #[must_use]
    pub fn status(&self) -> RemoteStatus {
        self.status
            .lock()
            .map_or(RemoteStatus::Connecting, |s| s.clone())
    }

    /// Runs `f` on the latest state (`None` until the first snapshot has arrived).
    pub fn with_state<T>(&self, f: impl FnOnce(&GameState) -> T) -> Option<T> {
        self.view
            .lock()
            .ok()
            .and_then(|v| v.as_ref().map(|v| f(&v.state)))
    }

    /// Canonical MIME from visible assets or received sounds, including recent one-shots.
    /// Metadata is session-local, bounded, and installed before notifying the webview.
    #[must_use]
    pub fn asset_mime(&self, sha256: &str) -> &'static str {
        self.view
            .lock()
            .ok()
            .and_then(|view| view.as_ref().map(|view| view.asset_mime(sha256)))
            .unwrap_or("image/webp")
    }

    /// The latest state, or an error until the first snapshot has arrived.
    pub fn snapshot(&self) -> Result<Snapshot, IpcError> {
        self.view
            .lock()
            .ok()
            .and_then(|v| v.as_ref().map(View::snapshot))
            .ok_or_else(|| IpcError::user("connecting", "waiting for the server"))
    }

    pub async fn submit(&self, envelope: IntentEnvelope) -> Result<IntentOutcome, IpcError> {
        Ok(self.connection.submit(envelope).await?)
    }

    pub fn close(&self) {
        self.connection.close();
    }
}
