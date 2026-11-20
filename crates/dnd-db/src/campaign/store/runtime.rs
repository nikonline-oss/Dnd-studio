//! Storage adapter for runtime.

use dnd_protocol::PluginRuntime;
use sqlx::{Row, SqliteConnection, SqlitePool};

use crate::error::DbResult;

pub(in crate::campaign) async fn plugin_runtime_updated(
    conn: &mut SqliteConnection,
    runtime: &PluginRuntime,
) -> DbResult<()> {
    sqlx::query("INSERT INTO plugin_runtime (id, dto) VALUES (1, ?) ON CONFLICT(id) DO UPDATE SET dto = excluded.dto")
        .bind(crate::runtime_store::encode(runtime)?).execute(conn).await?;
    Ok(())
}

pub(in crate::campaign) async fn load(pool: &SqlitePool) -> DbResult<PluginRuntime> {
    if let Some(row) = sqlx::query("SELECT dto FROM plugin_runtime WHERE id = 1")
        .fetch_optional(pool)
        .await?
    {
        return crate::runtime_store::decode(&row.try_get::<String, _>("dto")?);
    }
    Ok(PluginRuntime::default())
}
