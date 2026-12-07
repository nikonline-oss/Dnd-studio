//! Rebuild the projection from the journal (EV-2.4a, [ADR-0072]).
//!
//! The projection is normally written incrementally, one event at a time. That is the fast path
//! and it stays the only path for live play. A rebuild exists for the cases where incremental
//! application cannot express the answer: an undone event must disappear from the tables without
//! being deleted from the journal, and a projection that no longer matches the journal must be
//! reproduced from the facts rather than patched in place.
//!
//! What a rebuild is not:
//!
//! - **Not a second commit path.** It neither appends events nor writes receipts; the journal and
//!   the append-only tables are read-only here.
//! - **Not a replacement for the genesis rows.** A campaign's name and its local GM are written
//!   straight to tables when the file is created, with no event, so those tables are left alone.
//! - **Not a place to invent facts.** Events are replayed through the same [`project_event`] the
//!   live path uses, with the `created_at` they were stored with, so the tables come out the same
//!   way they did the first time.
//!
//! [ADR-0072]: ../../../docs/adr/0072-projection-rebuild.md

use std::collections::BTreeSet;

use dnd_protocol::{Event, Seq, plugin_store::PluginBatchBudget};
use sqlx::Row;

use super::{CampaignDb, projection, store::plugin_store};
use crate::error::DbResult;

/// Tables whose entire content comes from events and can therefore be rebuilt.
///
/// `users`, `chat_messages` and `dice_rolls` are deliberately absent. They are history: what was
/// said, what was rolled and who took part is not state that a later fact rewrites (ADR-0002,
/// ADR-0018). Clearing `users` would also fire `ON DELETE SET NULL` on chat senders, silently
/// erasing authorship from an append-only table. A rebuild therefore neither clears these tables
/// nor replays the events that feed them; it skips `ChatMessagePosted` and `UserJoined`.
///
/// Tables deliberately absent:
///
/// - `campaign_meta` — genesis rows written by `create` without an event;
/// - `compendia`, `compendium_entries`, `worlds`, `journal_links` — installed package data, not
///   produced by the journal;
/// - `event_log`, `intent_receipt`, `state_checkpoint`, `pending_ops` — append-only logs and the
///   local offline queue, which a rebuild must never touch.
pub const REBUILT_TABLES: &[&str] = &[
    "assets",
    "board_edges",
    "board_nodes",
    "boards",
    "characters",
    "combatants",
    "combats",
    "installed_plugins",
    "items",
    "journal_entries",
    "journal_folders",
    "library_folders",
    "maps",
    "playlists",
    "plugin_store",
    "plugin_runtime",
    "roll_requests",
    "token_effects",
    "tokens",
    "triggers",
    "zones",
];

/// `DELETE` statements for [`EVENT_DERIVED_TABLES`], one static literal each.
///
/// Static SQL, not a formatted table name: sqlx refuses dynamically built statements without an
/// explicit safety assertion, and an explicit list is what a reviewer can check against
/// `project_event`.
const CLEAR_STATEMENTS: &[&str] = &[
    "DELETE FROM assets",
    "DELETE FROM board_edges",
    "DELETE FROM board_nodes",
    "DELETE FROM boards",
    "DELETE FROM characters",
    "DELETE FROM combatants",
    "DELETE FROM combats",
    "DELETE FROM installed_plugins",
    "DELETE FROM items",
    "DELETE FROM journal_entries",
    "DELETE FROM journal_folders",
    "DELETE FROM library_folders",
    "DELETE FROM maps",
    "DELETE FROM playlists",
    "DELETE FROM plugin_store",
    "DELETE FROM plugin_runtime",
    "DELETE FROM roll_requests",
    "DELETE FROM token_effects",
    "DELETE FROM tokens",
    "DELETE FROM triggers",
    "DELETE FROM zones",
];

/// What one rebuild did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RebuildReport {
    /// Stored events replayed into the tables.
    pub replayed: usize,
    /// Stored events skipped because they were undone.
    pub skipped_voided: usize,
    /// Stored events skipped because their table is append-only history (chat and dice).
    pub skipped_history: usize,
    /// Tables cleared before replay.
    pub tables_cleared: usize,
}

impl CampaignDb {
    /// Every sequence an `EventVoided` event has undone, as ranges.
    ///
    /// Derived from the journal rather than from a second table: the journal is the record of what
    /// happened, and a voided set kept elsewhere could disagree with it.
    pub async fn voided_sequences(&self) -> DbResult<BTreeSet<Seq>> {
        let rows = sqlx::query("SELECT event FROM event_log ORDER BY seq")
            .fetch_all(&self.pool)
            .await?;
        let mut voided = BTreeSet::new();
        for row in rows {
            let event: Event = serde_json::from_str(&row.try_get::<String, _>("event")?)?;
            if let Event::EventVoided {
                target_seq,
                last_seq,
                ..
            } = event
            {
                let mut seq = target_seq.0;
                while seq <= last_seq.0 {
                    voided.insert(Seq(seq));
                    seq += 1;
                }
            }
        }
        Ok(voided)
    }

    /// Sequence number of the last closed scene, if any (ADR-0065).
    pub async fn last_scene_end(&self) -> DbResult<Option<Seq>> {
        let rows = sqlx::query("SELECT seq, event FROM event_log ORDER BY seq DESC LIMIT 64")
            .fetch_all(&self.pool)
            .await?;
        for row in rows {
            let event: Event = serde_json::from_str(&row.try_get::<String, _>("event")?)?;
            if matches!(event, Event::SceneEnded { .. }) {
                return Ok(Some(Seq(row.try_get::<i64, _>("seq")?)));
            }
        }
        Ok(None)
    }

    /// Whether the range `target..=last` contains a scene boundary.
    ///
    /// The policy in ADR-0065 only knows the *last* boundary; without this check an older boundary
    /// could be undone retroactively, which would silently redefine every undo window before it.
    pub async fn range_contains_scene_end(&self, target: Seq, last: Seq) -> DbResult<bool> {
        let rows =
            sqlx::query("SELECT event FROM event_log WHERE seq >= ? AND seq <= ? ORDER BY seq")
                .bind(target.0)
                .bind(last.0)
                .fetch_all(&self.pool)
                .await?;
        for row in rows {
            let event: Event = serde_json::from_str(&row.try_get::<String, _>("event")?)?;
            if matches!(event, Event::SceneEnded { .. }) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether every sequence in `target..=last` exists in the journal.
    pub async fn batch_exists(&self, target: Seq, last: Seq) -> DbResult<bool> {
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM event_log WHERE seq >= ? AND seq <= ?")
                .bind(target.0)
                .bind(last.0)
                .fetch_one(&self.pool)
                .await?;
        Ok(target.0 <= last.0 && count == last.0 - target.0 + 1)
    }

    /// Whether any event after `last` survives: not undone and not itself an undo or a boundary.
    ///
    /// This is the phase-1 dependency oracle (ADR-0073). It is conservative by design: touched
    /// patches would let a narrower answer, and they arrive with the first patch producer.
    pub async fn has_surviving_dependents(&self, last: Seq) -> DbResult<bool> {
        let voided = self.voided_sequences().await?;
        let rows = sqlx::query("SELECT seq, event FROM event_log WHERE seq > ? ORDER BY seq")
            .bind(last.0)
            .fetch_all(&self.pool)
            .await?;
        for row in rows {
            let seq = Seq(row.try_get::<i64, _>("seq")?);
            if voided.contains(&seq) {
                continue;
            }
            let event: Event = serde_json::from_str(&row.try_get::<String, _>("event")?)?;
            if !matches!(event, Event::EventVoided { .. } | Event::SceneEnded { .. }) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Drops every checkpoint at or after `seq`, because it was taken over undone facts.
    pub async fn prune_checkpoints_from(&self, seq: Seq) -> DbResult<u64> {
        let result = sqlx::query("DELETE FROM state_checkpoint WHERE seq >= ?")
            .bind(seq.0)
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected())
    }

    /// Rebuilds every event-derived table from the journal in one transaction.
    ///
    /// `voided` names the sequences whose facts must not be projected. An empty set reproduces the
    /// incremental projection exactly; a non-empty set is how an undone event stops being visible
    /// while it stays in the journal as the record of what happened.
    ///
    /// All or nothing: a failure mid-replay leaves the previous tables untouched, because the
    /// whole rebuild is one transaction.
    pub async fn rebuild_projection(&self, voided: &BTreeSet<Seq>) -> DbResult<RebuildReport> {
        let mut tx = self.pool.begin().await?;
        for statement in CLEAR_STATEMENTS {
            // `*statement` is a `&'static str`: every entry is a literal in this file.
            sqlx::query(*statement).execute(&mut *tx).await?;
        }
        let rows =
            sqlx::query("SELECT seq, batch_seq, event, created_at FROM event_log ORDER BY seq")
                .fetch_all(&mut *tx)
                .await?;
        let mut report = RebuildReport {
            tables_cleared: CLEAR_STATEMENTS.len(),
            ..RebuildReport::default()
        };
        let mut original_batch = None;
        let mut budget = PluginBatchBudget::default();
        for row in rows {
            let seq = Seq(row.try_get::<i64, _>("seq")?);
            if voided.contains(&seq) {
                report.skipped_voided += 1;
                continue;
            }
            let event: Event = serde_json::from_str(&row.try_get::<String, _>("event")?)?;
            // Legacy rows without a batch marker are individual facts. Never regroup surviving
            // events into new boundaries after a void; their original batch owns the budget.
            let batch = row.try_get::<Option<i64>, _>("batch_seq")?.unwrap_or(seq.0);
            if original_batch != Some(batch) {
                original_batch = Some(batch);
                budget = PluginBatchBudget::default();
            }
            budget.include(&event).map_err(plugin_store::invalid)?;
            // Conversation, rolls and participant identities are history with their own tables:
            // they are already in place, and inserting them again would either duplicate rows,
            // fail, or bump a version nothing asked to change.
            if matches!(
                event,
                Event::ChatMessagePosted { .. } | Event::UserJoined { .. }
            ) {
                report.skipped_history += 1;
                continue;
            }
            let at_ms: i64 = row.try_get("created_at")?;
            projection::project_event(&mut tx, &event, at_ms).await?;
            report.replayed += 1;
        }
        tx.commit().await?;
        Ok(report)
    }
}
