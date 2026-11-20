//! Storage adapter for library_folders.

use dnd_protocol::{LibraryFolderDto, LibraryFolderId};
use sqlx::{SqliteConnection, SqlitePool};

use crate::error::DbResult;

pub(in crate::campaign) async fn load_library_folders(
    pool: &SqlitePool,
) -> DbResult<Vec<LibraryFolderDto>> {
    super::json::load(pool, "SELECT dto FROM library_folders ORDER BY id").await
}

pub(in crate::campaign) async fn upsert_folder(
    conn: &mut SqliteConnection,
    folder: &LibraryFolderDto,
) -> DbResult<()> {
    sqlx::query(
        "INSERT INTO library_folders (id, parent_id, dto, version) VALUES (?, ?, ?, ?) \
         ON CONFLICT (id) DO UPDATE SET parent_id = excluded.parent_id, \
             dto = excluded.dto, version = excluded.version",
    )
    .bind(folder.id.to_string())
    .bind(folder.parent.map(|p| p.to_string()))
    .bind(serde_json::to_string(folder)?)
    .bind(folder.version.0)
    .execute(conn)
    .await?;
    Ok(())
}

pub(in crate::campaign) async fn library_folder_deleted(
    conn: &mut SqliteConnection,
    id: LibraryFolderId,
) -> DbResult<()> {
    sqlx::query("DELETE FROM library_folders WHERE id = ?")
        .bind(id.to_string())
        .execute(conn)
        .await?;
    Ok(())
}
