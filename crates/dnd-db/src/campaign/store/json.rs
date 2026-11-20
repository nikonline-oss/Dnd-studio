//! Common operations for entities already stored as complete protocol JSON.
//! Callers supply fixed SQL: tables, conflict rules and foreign keys remain explicit.

use std::fmt::Display;

use dnd_protocol::Version;
use serde::{Serialize, de::DeserializeOwned};
use sqlx::{SqliteConnection, SqlitePool};

use crate::error::DbResult;

pub(super) async fn load<T: DeserializeOwned>(
    pool: &SqlitePool,
    sql: &'static str,
) -> DbResult<Vec<T>> {
    sqlx::query_scalar::<_, String>(sql)
        .fetch_all(pool)
        .await?
        .into_iter()
        .map(|json| Ok(serde_json::from_str(&json)?))
        .collect()
}

/// The shared `(id, dto, version)` representation of triggers, effects, rolls and playlists.
pub(super) async fn upsert_versioned<T: Serialize>(
    conn: &mut SqliteConnection,
    sql: &'static str,
    id: impl Display,
    dto: &T,
    version: Version,
) -> DbResult<()> {
    sqlx::query(sql)
        .bind(id.to_string())
        .bind(serde_json::to_string(dto)?)
        .bind(version.0)
        .execute(conn)
        .await?;
    Ok(())
}
