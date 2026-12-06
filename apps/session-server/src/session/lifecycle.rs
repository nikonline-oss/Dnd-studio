//! Lifecycle for the session task.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicUsize};

use anyhow::Context as _;
use dnd_db::{CampaignDb, CampaignEngine, LocalUser};
use dnd_game_core::IntentWindow;
use dnd_protocol::{SessionId, UserDto};
use tokio::sync::{broadcast, mpsc, watch};

use crate::now_ms;

use super::SessionHandle;

impl SessionHandle {
    /// Loads the campaign file and starts the session task.
    pub async fn start(id: SessionId, campaign: &Path) -> anyhow::Result<Self> {
        let (db, _) = CampaignDb::open(campaign, now_ms()).await?;
        let gm = match db.local_user().await {
            Ok(Some(LocalUser { id, name, role })) => UserDto { id, name, role },
            Ok(None) => {
                db.close().await.ok();
                anyhow::bail!("the campaign has no GM user");
            }
            Err(e) => {
                db.close().await.ok();
                return Err(e.into());
            }
        };
        let rng = dnd_db::OsRng::new().context("the OS random source is unavailable")?;
        let engine = CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(rng), now_ms())
            .await?
            .with_checkpoint_policy(dnd_db::CheckpointPolicy::every(100, 3));
        let name = engine.state().campaign.name.clone();
        let assets = campaign
            .parent()
            .map(|p| p.join("assets"))
            .unwrap_or_default();
        let (tx, rx) = mpsc::channel(256);
        let (events, _) = broadcast::channel(256);
        let (closing, closed) = watch::channel(None);
        let handle = Self {
            id,
            gm,
            name,
            tx,
            events: events.clone(),
            closed,
            connections: Arc::new(AtomicUsize::new(0)),
            last_activity: Arc::new(AtomicI64::new(now_ms())),
        };
        let last_activity = handle.last_activity.clone();
        tokio::spawn(async move {
            let reason = super::runtime::run(engine, rx, events, last_activity, assets).await;
            let _ = closing.send(Some(reason));
        });
        tracing::info!(session = %id, "session loaded");
        Ok(handle)
    }
}
