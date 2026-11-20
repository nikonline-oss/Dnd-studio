//! File lifecycle, backup and checkpoint; no event projection.

use std::path::{Path, PathBuf};

use dnd_game_core::GameState;
use sqlx::SqlitePool;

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
        let state = GameState::new(name);
        write_campaign_meta(&mut tx, &state.campaign).await?;
        set_meta(&mut tx, META_LOCAL_USER, &gm.id.to_string()).await?;
        super::store::users::create_local(&mut tx, gm, now_ms).await?;
        tx.commit().await?;

        Ok(Self {
            pool,
            path: path.to_owned(),
        })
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
