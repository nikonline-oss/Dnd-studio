//! Storage adapter for items.

use dnd_protocol::{ItemDto, ItemId};
use sqlx::{SqliteConnection, SqlitePool};

use crate::error::DbResult;

pub(in crate::campaign) async fn load_items(pool: &SqlitePool) -> DbResult<Vec<ItemDto>> {
    super::json::load(pool, "SELECT dto FROM items ORDER BY id").await
}

pub(in crate::campaign) async fn item_created(
    conn: &mut SqliteConnection,
    item: &ItemDto,
) -> DbResult<()> {
    sqlx::query(
        "INSERT INTO items(id, dto) VALUES (?, ?) ON CONFLICT(id) DO UPDATE SET dto=excluded.dto",
    )
    .bind(item.id.to_string())
    .bind(serde_json::to_string(item)?)
    .execute(conn)
    .await?;
    Ok(())
}

pub(in crate::campaign) async fn item_deleted(
    conn: &mut SqliteConnection,
    id: ItemId,
) -> DbResult<()> {
    sqlx::query("DELETE FROM items WHERE id = ?")
        .bind(id.to_string())
        .execute(conn)
        .await?;
    Ok(())
}
