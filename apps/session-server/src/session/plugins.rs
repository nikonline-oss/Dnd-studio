//! Plugins for the session task.

use std::path::Path;

use dnd_db::CampaignEngine;
use dnd_game_core::sees_everything;
use dnd_protocol::{Intent, IntentEnvelope, RejectReason, Role};

/// Package I/O stays in the adapter. The engine records validation rejections after checking
/// receipts, while all permission/rule checks still run in the deterministic core.
pub(super) async fn plugin_precondition(
    engine: &CampaignEngine,
    assets: &Path,
    envelope: &IntentEnvelope,
    role: Role,
) -> anyhow::Result<Result<(), RejectReason>> {
    let Intent::InstallPlugin { plugin } = &envelope.intent else {
        return Ok(Ok(()));
    };
    if !sees_everything(role) {
        return Ok(Ok(()));
    }
    if !dnd_assets::is_sha256_hex(&plugin.archive_sha256) {
        return Ok(Err(RejectReason::invalid("archive_sha256")));
    }
    let expected = plugin.as_ref().clone();
    let versions: Vec<_> = engine
        .state()
        .plugins
        .values()
        .map(|p| (p.id.clone(), p.version.clone()))
        .collect();
    let path = assets
        .join("plugins")
        .join(format!("{}.dndplugin", plugin.archive_sha256));
    tokio::task::spawn_blocking(move || -> anyhow::Result<Result<(), RejectReason>> {
        let invalid = || Ok(Err(RejectReason::invalid("plugin.package")));
        let metadata = match std::fs::metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return invalid(),
            Err(error) => return Err(error.into()),
        };
        if metadata.len() > dnd_plugin::PackageLimits::DEFAULT.max_package_bytes {
            return invalid();
        }
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return invalid(),
            Err(error) => return Err(error.into()),
        };
        let package = match dnd_plugin::read_package(&bytes, dnd_plugin::PackageLimits::default()) {
            Ok(package) => package,
            Err(_) => return invalid(),
        };
        if package.to_dto() != expected {
            return invalid();
        }
        let app = dnd_plugin::semver::Version::parse(env!("CARGO_PKG_VERSION"))?;
        if let Err(error) = dnd_plugin::check_app_compat(&package.manifest, &app).and_then(|()| {
            dnd_plugin::check_dependency_versions(
                &package.manifest,
                versions
                    .iter()
                    .map(|(id, version)| (id.as_str(), version.as_str())),
            )
        }) {
            return Ok(Err(RejectReason::invalid(&format!(
                "plugin.{}",
                error.code()
            ))));
        }
        Ok(Ok(()))
    })
    .await?
}
