//! File lifecycle, backup and checkpoint; no event projection.

use std::path::{Path, PathBuf};

use dnd_game_core::{GameState, JournalChain, StateCheckpoint};
use dnd_protocol::Seq;
use sqlx::SqlitePool;

use super::checkpoints::DEFAULT_CHECKPOINT_RETENTION;
use super::metadata::{META_LOCAL_USER, set_meta, write_campaign_meta};
use super::{CampaignDb, LocalUser, OpenReport};
use crate::backup::create_backup;
use crate::connect::{CAMPAIGN_MIGRATOR, has_pending_migrations, migrate, pool, quick_check};
use crate::error::{DbError, DbResult};

impl CampaignDb {
    /// Creates a new campaign file. Fails if `path` already exists.
    pub async fn create(path: &Path, name: &str, gm: &LocalUser, now_ms: i64) -> DbResult<Self> {
        if path.exists() {
            return Err(DbError::AlreadyExists(path.to_owned()));
        }
        let pool = pool(path, true).await?;
        migrate(&pool, &CAMPAIGN_MIGRATOR).await?;

        let mut tx = pool.begin().await?;
        let mut state = GameState::new(name);
        write_campaign_meta(&mut tx, &state.campaign).await?;
        set_meta(&mut tx, META_LOCAL_USER, &gm.id.to_string()).await?;
        super::store::users::create_local(&mut tx, gm, now_ms).await?;
        tx.commit().await?;

        // ADR-0071: the campaign does not start with an event, so its genesis state is recorded as
        // the baseline checkpoint at seq 0. Without it, "replay the journal" could never describe
        // the campaign name and its local GM, both written directly to tables.
        let gm_dto = dnd_protocol::UserDto {
            id: gm.id,
            name: gm.name.clone(),
            role: gm.role,
        };
        state.users.insert(gm.id, gm_dto);
        let baseline = StateCheckpoint::capture(&state, Seq(0), JournalChain::genesis());
        let db = Self {
            pool,
            path: path.to_owned(),
        };
        db.save_state_checkpoint(&baseline, now_ms, DEFAULT_CHECKPOINT_RETENTION)
            .await?;
        Ok(db)
    }

    /// Opens an existing campaign: integrity check, backup before pending migrations, migrate.
    pub async fn open(path: &Path, now_ms: i64) -> DbResult<(Self, OpenReport)> {
        quick_check(path).await?;
        let pool = pool(path, false).await?;
        let mut report = OpenReport::default();
        let prepared = async {
            if has_pending_migrations(&pool, &CAMPAIGN_MIGRATOR).await? {
                report.pre_migration_backup =
                    Some(create_backup(&pool, path, "pre-migration", now_ms).await?);
                migrate(&pool, &CAMPAIGN_MIGRATOR).await?;
            }
            Ok::<(), DbError>(())
        }
        .await;
        if let Err(e) = prepared {
            // Release the file before returning (Windows keeps it locked otherwise).
            pool.close().await;
            return Err(e);
        }
        Ok((
            Self {
                pool,
                path: path.to_owned(),
            },
            report,
        ))
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    #[must_use]
    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    /// Writes a consistent copy of the database to `target` (for an archive); `target` must not
    /// exist.
    pub async fn copy_to(&self, target: &Path) -> DbResult<()> {
        if target.exists() {
            return Err(DbError::AlreadyExists(target.to_owned()));
        }
        crate::backup::vacuum_into(&self.pool, target).await
    }

    /// Takes a backup now.
    pub async fn backup(&self, reason: &str, now_ms: i64) -> DbResult<PathBuf> {
        create_backup(&self.pool, &self.path, reason, now_ms).await
    }

    /// Moves WAL contents into the main file (periodic flush / before closing).
    pub async fn checkpoint(&self) -> DbResult<()> {
        sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)")
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Checkpoints and closes all connections.
    pub async fn close(self) -> DbResult<()> {
        self.checkpoint().await?;
        self.pool.close().await;
        Ok(())
    }
}
