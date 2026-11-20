//! Storage adapter for playlists.

use dnd_protocol::{PlaylistDto, PlaylistId};
use sqlx::{SqliteConnection, SqlitePool};

use crate::error::DbResult;

pub(in crate::campaign) async fn load_playlists(pool: &SqlitePool) -> DbResult<Vec<PlaylistDto>> {
    super::json::load(pool, "SELECT dto FROM playlists ORDER BY id").await
}

pub(in crate::campaign) async fn upsert_playlist(
    conn: &mut SqliteConnection,
    playlist: &PlaylistDto,
) -> DbResult<()> {
    super::json::upsert_versioned(conn, "INSERT INTO playlists (id, dto, version) VALUES (?, ?, ?) ON CONFLICT (id) DO UPDATE SET dto = excluded.dto, version = excluded.version", playlist.id, playlist, playlist.version).await
}

pub(in crate::campaign) async fn playlist_deleted(
    conn: &mut SqliteConnection,
    id: PlaylistId,
) -> DbResult<()> {
    sqlx::query("DELETE FROM playlists WHERE id = ?")
        .bind(id.to_string())
        .execute(conn)
        .await?;
    Ok(())
}
