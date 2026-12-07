//! Validated content-addressed plugin rows. The caller owns the transaction.

use crate::error::{DbError, DbResult};
use dnd_protocol::plugin_store::{
    self, PluginStoreChange, PluginStoreError, PluginStoreRows, PluginStoreState,
};
use sqlx::{Row, SqliteConnection, SqlitePool, sqlite::SqliteRow};

pub(in crate::campaign) fn invalid(error: PluginStoreError) -> DbError {
    DbError::InvalidData {
        column: "plugin_store",
        details: error.code().to_owned(),
    }
}

/// Validates the final namespace on the same connection before changing any row.
pub(in crate::campaign) async fn apply(
    conn: &mut SqliteConnection,
    namespace: &str,
    changes: &[PluginStoreChange],
    at_ms: i64,
) -> DbResult<()> {
    plugin_store::validate_namespace(namespace).map_err(invalid)?;
    let rows = sqlx::query(
        "SELECT plugin_sha256, key, value FROM plugin_store WHERE plugin_sha256 = ? ORDER BY key",
    )
    .bind(namespace)
    .fetch_all(&mut *conn)
    .await?;
    let mut state = decode(rows)?;
    let committed = state.remove(namespace).unwrap_or_default();
    plugin_store::validate_store_batch(changes, &committed).map_err(invalid)?;
    for change in changes {
        match change {
            PluginStoreChange::Set { key, value } => {
                sqlx::query("INSERT INTO plugin_store (plugin_sha256, key, value, updated_at) VALUES (?, ?, ?, ?) ON CONFLICT (plugin_sha256, key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at")
                    .bind(namespace).bind(key).bind(serde_json::to_string(value)?).bind(at_ms)
                    .execute(&mut *conn).await?;
            }
            PluginStoreChange::Delete { key } => {
                sqlx::query("DELETE FROM plugin_store WHERE plugin_sha256 = ? AND key = ?")
                    .bind(namespace)
                    .bind(key)
                    .execute(&mut *conn)
                    .await?;
            }
        }
    }
    Ok(())
}

pub(in crate::campaign) async fn load(pool: &SqlitePool) -> DbResult<PluginStoreState> {
    let rows = sqlx::query(
        "SELECT plugin_sha256, key, value FROM plugin_store ORDER BY plugin_sha256, key",
    )
    .fetch_all(pool)
    .await?;
    decode(rows)
}

fn decode(rows: Vec<SqliteRow>) -> DbResult<PluginStoreState> {
    let mut state = PluginStoreState::new();
    for row in rows {
        let namespace: String = row.try_get("plugin_sha256")?;
        let key: String = row.try_get("key")?;
        let value = serde_json::from_str(&row.try_get::<String, _>("value")?).map_err(|_| {
            DbError::InvalidData {
                column: "plugin_store.value",
                details: "invalid_json".to_owned(),
            }
        })?;
        state.entry(namespace).or_default().insert(key, value);
    }
    for (namespace, rows) in &state {
        plugin_store::validate_namespace(namespace).map_err(invalid)?;
        validate_rows(rows)?;
    }
    Ok(state)
}

fn validate_rows(rows: &PluginStoreRows) -> DbResult<()> {
    plugin_store::validate_store_batch(&[], rows).map_err(invalid)
}
