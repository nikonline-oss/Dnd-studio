//! Shared fixtures for the runner integration tests.
//!
//! Compiled into each test binary that declares `mod support;`. Not every binary uses every
//! helper, so the module scopes `dead_code` off instead of duplicating fixtures per file.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use dnd_db::{CampaignDb, CampaignEngine, LocalUser};
use dnd_game_core::{Actor, IntentWindow, SplitMix64};
use dnd_plugin_adapter::EffectLimits;
use dnd_plugin_host::{AllowedSource, HelperLocation, Host, HostPolicy};
use dnd_plugin_runner::{RunError, RunOutcome, Runner};
use dnd_protocol::plugin_store::PluginStoreRows;
use dnd_protocol::{Event, Intent, IntentEnvelope, IntentId, PluginDto, PluginKind, Role, UserId};

pub fn helper() -> HelperLocation {
    if let Ok(path) = std::env::var("DND_PLUGIN_HELPER") {
        return HelperLocation::Explicit(PathBuf::from(path));
    }
    let exe = std::env::current_exe().unwrap();
    let target = exe
        .parent()
        .and_then(|deps| deps.parent())
        .expect("target/debug directory");
    let path = target.join(if cfg!(windows) {
        "dnd-plugin-helper.exe"
    } else {
        "dnd-plugin-helper"
    });
    assert!(
        path.is_file(),
        "{} is missing; run `cargo build -p dnd-plugin-host --bin dnd-plugin-helper`",
        path.display()
    );
    HelperLocation::Explicit(path)
}

pub fn host() -> Arc<Host> {
    let policy = HostPolicy {
        guest_wall_ms: Some(2_000),
        parent_deadline_ms: Some(5_000),
        ..HostPolicy::v0()
    };
    Arc::new(Host::new(policy, helper()).unwrap())
}

pub async fn engine(dir: &std::path::Path) -> (CampaignEngine, Actor) {
    let gm = LocalUser {
        id: UserId::new_v7(),
        name: "GM".into(),
        role: Role::Gm,
    };
    let db = CampaignDb::create(&dir.join("campaign.sqlite"), "Runs", &gm, 0)
        .await
        .unwrap();
    let engine = CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(11)), 0)
        .await
        .unwrap();
    let actor = Actor {
        user_id: gm.id,
        role: gm.role,
    };
    (engine, actor)
}

pub fn plugin(id: &str, archive: &str) -> PluginDto {
    PluginDto {
        feature_settings: BTreeMap::new(),
        id: id.to_owned(),
        version: "1.0.0".into(),
        kind: PluginKind::Content,
        name: dnd_protocol::plugin::Label::Text("Runner".into()),
        license: "MIT".into(),
        attribution: None,
        archive_sha256: archive.to_owned(),
        system: None,
        theme: None,
        trigger_templates: Vec::new(),
    }
}

pub async fn install(engine: &mut CampaignEngine, actor: &Actor, id: &str, archive: &str) {
    engine
        .commit_events(
            vec![Event::PluginInstalled {
                plugin: Box::new(plugin(id, archive)),
            }],
            Some(actor.user_id),
            1,
        )
        .await
        .unwrap();
}

pub fn invocation(plugin_id: &str, archive: &str) -> IntentEnvelope {
    IntentEnvelope {
        intent_id: IntentId::new_v7(),
        expected_version: None,
        ts_ms: 0,
        intent: Intent::InvokePluginEntrypoint {
            plugin_id: plugin_id.into(),
            entrypoint: "server".into(),
            input: "{}".into(),
            expected_archive_sha256: archive.to_owned(),
        },
    }
}

pub fn source(body: &str) -> AllowedSource {
    AllowedSource::internal_fixture("runner-fixture", body, 1)
}

pub fn runner() -> Runner {
    Runner::new(
        host(),
        "campaign-a",
        EffectLimits::new(64, 64 * 1024).unwrap(),
    )
}

/// A runner whose helper path does not exist: proves a path was reached without a guest.
pub fn missing_runner(campaign: &str) -> Runner {
    let dir = tempfile::tempdir().unwrap();
    let helper = dir.path().join("helper-does-not-exist");
    Runner::new(
        Arc::new(Host::new(HostPolicy::v0(), HelperLocation::Explicit(helper)).unwrap()),
        campaign,
        EffectLimits::new(64, 64 * 1024).unwrap(),
    )
}

pub async fn run(
    engine: &mut CampaignEngine,
    actor: &Actor,
    envelope: &IntentEnvelope,
    body: &str,
) -> Result<RunOutcome, RunError> {
    runner()
        .invoke(engine, envelope, actor, 10, &source(body))
        .await
}

pub fn store_rows(engine: &CampaignEngine, archive: &str) -> PluginStoreRows {
    engine
        .state()
        .plugin_store
        .get(archive)
        .cloned()
        .unwrap_or_default()
}
