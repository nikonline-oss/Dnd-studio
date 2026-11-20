//! Archive for the session task.

use std::path::Path;

use dnd_db::{ARCHIVE_FORMAT, ArchiveManifest, CampaignEngine, write_archive};

use crate::now_ms;

pub(super) async fn export(
    engine: &CampaignEngine,
    assets: &Path,
    out: &Path,
) -> anyhow::Result<()> {
    engine.checkpoint().await?;
    let copy = out.with_extension("sqlite");
    engine.db().copy_to(&copy).await?;
    let manifest = ArchiveManifest {
        format: ARCHIVE_FORMAT,
        name: engine.state().campaign.name.clone(),
        exported_at_ms: now_ms(),
        generator: format!("dnd-session-server {}", env!("CARGO_PKG_VERSION")),
    };
    let (assets, out_path, copy_path) = (assets.to_owned(), out.to_owned(), copy.clone());
    let written = tokio::task::spawn_blocking(move || {
        write_archive(&out_path, &copy_path, &assets, &manifest, false)
    })
    .await;
    std::fs::remove_file(&copy).ok();
    written??;
    Ok(())
}
