//! One transaction owns the offline operation, event log and all projection writes.
//! Repository operations receive that same connection and never start transactions.

use dnd_protocol::Event;
use sqlx::SqliteConnection;

use super::metadata::{META_SYSTEM_PLUGIN, set_meta, write_campaign_meta};
use super::pending::{insert_pending, mark_projected};
use super::store::{
    assets, boards, characters, chat, combat, effects, items, journal, library_folders, maps,
    playlists, plugin_store, plugins, roll_requests, runtime, tokens, triggers, users,
};
use super::{BatchRecord, CampaignDb};
use crate::error::{DbError, DbResult};

impl CampaignDb {
    /// Appends batches to `event_log` and applies them to the tables, all in one transaction.
    pub async fn project(&self, records: &[BatchRecord]) -> DbResult<()> {
        self.project_with_pending(records, None, None).await
    }

    /// Atomically persist an offline intent together with its locally accepted events.
    pub async fn project_with_pending(
        &self,
        records: &[BatchRecord],
        pending: Option<&dnd_protocol::IntentEnvelope>,
        projected_id: Option<i64>,
    ) -> DbResult<()> {
        if records.is_empty() {
            return Ok(());
        }
        let mut tx = self.pool.begin().await?;
        if let Some(envelope) = pending {
            insert_pending(&mut tx, envelope, records[0].at_ms, true).await?;
        }
        if let Some(id) = projected_id {
            mark_projected(&mut tx, id).await?;
        }
        if pending.is_some() || projected_id.is_some() {
            set_meta(&mut tx, "local.speculative", "1").await?;
        }
        for record in records {
            dnd_protocol::plugin_store::validate_event_batch(&record.batch.events)
                .map_err(plugin_store::invalid)?;
            // The receipt is written for every batch that names an intent, even one without
            // events: an accepted no-op must survive a restart like any other outcome.
            if let Some(intent_id) = record.batch.caused_by {
                super::event_log::insert_receipt(
                    &mut tx,
                    intent_id,
                    record.intent_hash,
                    record.batch.last_seq(),
                    record.at_ms,
                )
                .await?;
            } else if record.batch.events.is_empty() {
                // A batch with neither an intent nor events has nothing to remember or project.
                continue;
            }
            let mut seq = record.batch.seq;
            for event in &record.batch.events {
                super::event_log::append(&mut tx, record, seq, event).await?;
                project_event(&mut tx, event, record.at_ms).await?;
                seq = seq.next();
            }
        }
        tx.commit().await?;
        Ok(())
    }
}

pub(super) async fn project_event(
    conn: &mut SqliteConnection,
    event: &Event,
    at_ms: i64,
) -> DbResult<()> {
    dnd_protocol::plugin_store::validate_event_batch(std::slice::from_ref(event))
        .map_err(plugin_store::invalid)?;
    match event {
        Event::ImagePresentationChanged { presentation } => {
            set_meta(
                conn,
                "campaign.presented_image",
                &serde_json::to_string(presentation)?,
            )
            .await
        }
        Event::GameTimeAdvanced { clock } => {
            set_meta(conn, "game_clock", &serde_json::to_string(clock)?).await
        }
        Event::CampaignMetaUpdated { campaign } => write_campaign_meta(conn, campaign).await,
        Event::MapCreated { map } | Event::MapUpdated { map } => maps::upsert_map(conn, map).await,
        Event::FogApplied { map_id, op } => maps::fog_applied(conn, *map_id, op).await,
        Event::FogReset { map_id, covered } => maps::fog_reset(conn, *map_id, *covered).await,
        Event::MapDeleted { id } => maps::map_deleted(conn, *id).await,
        Event::TokenCreated { token } | Event::TokenUpdated { token } => {
            tokens::upsert_token(conn, token).await
        }
        Event::TokenMoved { id, x, y } => tokens::token_moved(conn, *id, *x, *y).await,
        Event::TokenDeleted { id } => tokens::token_deleted(conn, *id).await,
        Event::CharacterDeleted { id } => characters::character_deleted(conn, *id).await,
        Event::CharacterCreated { character } | Event::CharacterUpdated { character } => {
            characters::upsert_character(conn, character).await
        }
        Event::JournalEntryCreated { entry } | Event::JournalEntryUpdated { entry } => {
            journal::upsert_journal_entry(conn, entry, at_ms).await
        }
        Event::JournalEntryDeleted { id } => journal::journal_entry_deleted(conn, *id).await,
        Event::JournalFolderCreated { folder } | Event::JournalFolderUpdated { folder } => {
            journal::journal_folder_created(conn, folder).await
        }
        Event::JournalFolderDeleted { id } => journal::journal_folder_deleted(conn, *id).await,
        Event::ChatMessagePosted { message } => {
            chat::insert_chat_message(conn, message, at_ms).await
        }
        Event::RulesViewUpdated { .. } => Ok(()),
        Event::ItemCreated { item } | Event::ItemUpdated { item } => {
            items::item_created(conn, item).await
        }
        Event::ItemDeleted { id } => items::item_deleted(conn, *id).await,
        Event::PluginRuntimeUpdated { runtime } => {
            runtime::plugin_runtime_updated(conn, runtime).await
        }
        Event::PluginInstalled { plugin } => plugins::plugin_installed(conn, plugin, at_ms).await,
        Event::PluginUninstalled { id } => plugins::plugin_uninstalled(conn, id).await,
        Event::SystemPluginSet { id } => {
            set_meta(conn, META_SYSTEM_PLUGIN, id.as_deref().unwrap_or_default()).await
        }
        Event::UserJoined { user } => users::upsert_user(conn, user, at_ms).await,
        Event::BoardCreated { board } | Event::BoardUpdated { board } => {
            boards::upsert_board(conn, board).await
        }
        Event::BoardDeleted { id } => boards::board_deleted(conn, *id).await,
        Event::BoardNodeCreated { node } | Event::BoardNodeUpdated { node } => {
            boards::upsert_node(conn, node).await
        }
        Event::BoardNodeMoved { id, x, y } => boards::board_node_moved(conn, *id, *x, *y).await,
        Event::BoardNodeDeleted { id } => boards::board_node_deleted(conn, *id).await,
        Event::BoardEdgeCreated { edge } | Event::BoardEdgeUpdated { edge } => {
            boards::upsert_edge(conn, edge).await
        }
        Event::BoardEdgeDeleted { id } => boards::board_edge_deleted(conn, *id).await,
        Event::ZoneCreated { zone } | Event::ZoneUpdated { zone } => {
            maps::zone_created(conn, zone).await
        }
        Event::ZoneDeleted { id } => maps::zone_deleted(conn, *id).await,
        Event::TriggerCreated { trigger } | Event::TriggerUpdated { trigger } => {
            triggers::upsert_trigger(conn, trigger).await
        }
        Event::TriggerDeleted { id } => triggers::trigger_deleted(conn, *id).await,
        // The GM's log: kept in event_log only; its effects are events of their own.
        Event::TriggerFired { .. } => Ok(()),
        Event::TokenEffectApplied { effect } | Event::TokenEffectUpdated { effect } => {
            effects::upsert_effect(conn, effect).await
        }
        Event::TokenEffectRemoved { id, .. } => effects::token_effect_removed(conn, *id).await,
        Event::RollRequested { request } | Event::RollRequestUpdated { request } => {
            roll_requests::upsert_request(conn, request).await
        }
        Event::LibraryFolderCreated { folder } | Event::LibraryFolderUpdated { folder } => {
            library_folders::upsert_folder(conn, folder).await
        }
        Event::LibraryFolderDeleted { id } => {
            library_folders::library_folder_deleted(conn, *id).await
        }
        Event::AssetUpdated { asset } => assets::asset_updated(conn, asset).await,
        // Playback (including pauses/seeks) has no projection rows; a campaign opens in silence.
        Event::SoundPlayed { .. } | Event::SoundStopped { .. } => Ok(()),
        // Undo and the scene boundary are journal facts (ADR-0073): the voided set and the last
        // boundary are derived by reading `event_log`, so a rebuild must not write rows for them.
        Event::EventVoided { .. } | Event::SceneEnded { .. } => Ok(()),
        Event::PluginStoreChanged {
            plugin_sha256,
            changes,
        } => plugin_store::apply(conn, plugin_sha256, changes, at_ms).await,
        // Journal records are a plugin's own log, kept in `event_log` as the fact of their
        // recording; they are not projected into a table of their own (ADR-0075).
        Event::PluginJournalRecorded { .. } => Ok(()),
        // The dice audit is the journal row itself (ADR-0079); there is no table to write.
        Event::PluginDiceRolled { .. } => Ok(()),
        Event::PlaylistCreated { playlist } | Event::PlaylistUpdated { playlist } => {
            playlists::upsert_playlist(conn, playlist).await
        }
        Event::PlaylistDeleted { id } => playlists::playlist_deleted(conn, *id).await,
        // Only recipients see placeholders; the authority never commits one.
        Event::Redacted => Err(DbError::InvalidData {
            column: "event_log.event",
            details: "a redacted event cannot be stored".to_owned(),
        }),
        Event::AssetRegistered { asset } => assets::insert_asset(conn, asset, at_ms).await,
        Event::CombatStarted { combat } | Event::CombatUpdated { combat } => {
            combat::upsert_combat(conn, combat).await
        }
        Event::CombatEnded { id } => combat::combat_ended(conn, *id).await,
        Event::CombatantAdded { combatant } | Event::CombatantUpdated { combatant } => {
            combat::upsert_combatant(conn, combatant).await
        }
        Event::CombatantRemoved { id } => combat::combatant_removed(conn, *id).await,
    }
}
