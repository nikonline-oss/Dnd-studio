//! Storage adapter for plugins.

use dnd_protocol::PluginDto;
use sqlx::{SqliteConnection, SqlitePool};

use crate::error::DbResult;

pub(in crate::campaign) async fn load_plugins(pool: &SqlitePool) -> DbResult<Vec<PluginDto>> {
    super::json::load(pool, "SELECT dto FROM installed_plugins ORDER BY id").await
}
pub(in crate::campaign) async fn plugin_installed(
    conn: &mut SqliteConnection,
    plugin: &PluginDto,
    at_ms: i64,
) -> DbResult<()> {
    sqlx::query(
        "INSERT INTO installed_plugins (id, version, active, installed_at, dto)                  VALUES (?, ?, 1, ?, ?)                  ON CONFLICT (id) DO UPDATE SET version = excluded.version, dto = excluded.dto,                      active = 1, row_version = row_version + 1",
    )
    .bind(&plugin.id)
    .bind(&plugin.version)
    .bind(at_ms)
    .bind(serde_json::to_string(plugin)?)
    .execute(&mut *conn)
    .await?;
    Ok(())
}
pub(in crate::campaign) async fn plugin_uninstalled(
    conn: &mut SqliteConnection,
    id: &str,
) -> DbResult<()> {
    sqlx::query("DELETE FROM installed_plugins WHERE id = ?")
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}
