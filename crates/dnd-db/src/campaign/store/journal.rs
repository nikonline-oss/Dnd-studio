//! Storage adapter for journal.

use dnd_protocol::{
    JournalEntryDto, JournalEntryId, JournalFolderDto, JournalFolderId, UserId, Version,
};
use sqlx::{FromRow, SqliteConnection, SqlitePool};

use crate::codec::{enum_from_str, enum_to_str, opt_uuid_from_str, uuid_from_str};
use crate::error::DbResult;

pub(in crate::campaign) async fn load_journal(pool: &SqlitePool) -> DbResult<Vec<JournalEntryDto>> {
    let mut values = Vec::new();
    for row in sqlx::query(
        "SELECT id, folder_id, title, markdown, sort_order, visibility, players_can_edit, \
         author_user_id, table_data, version FROM journal_entries ORDER BY id",
    )
    .fetch_all(pool)
    .await?
    {
        let entry = StoredJournalEntry::from_row(&row)?.into_dto()?;
        values.push(entry);
    }
    Ok(values)
}
pub(in crate::campaign) async fn load_journal_folders(
    pool: &SqlitePool,
) -> DbResult<Vec<JournalFolderDto>> {
    let mut values = Vec::new();
    for row in sqlx::query(
        "SELECT id, parent_id, name, sort_order, version FROM journal_folders ORDER BY id",
    )
    .fetch_all(pool)
    .await?
    {
        let folder = StoredJournalFolder::from_row(&row)?.into_dto()?;
        values.push(folder);
    }
    Ok(values)
}
pub(in crate::campaign) async fn upsert_journal_entry(
    conn: &mut SqliteConnection,
    e: &JournalEntryDto,
    at_ms: i64,
) -> DbResult<()> {
    let stored = StoredJournalEntry::from_dto(e)?;
    sqlx::query(
        "INSERT INTO journal_entries (id, folder_id, title, markdown, sort_order, visibility, \
         players_can_edit, author_user_id, table_data, created_at, updated_at, version) \
     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
     ON CONFLICT (id) DO UPDATE SET \
         folder_id = excluded.folder_id, title = excluded.title, markdown = excluded.markdown, \
         sort_order = excluded.sort_order, visibility = excluded.visibility, \
         players_can_edit = excluded.players_can_edit, \
         author_user_id = excluded.author_user_id, table_data = excluded.table_data, \
         updated_at = excluded.updated_at, version = excluded.version",
    )
    .bind(&stored.id)
    .bind(&stored.folder_id)
    .bind(&stored.title)
    .bind(&stored.markdown)
    .bind(stored.sort_order)
    .bind(&stored.visibility)
    .bind(stored.players_can_edit)
    .bind(&stored.author_user_id)
    .bind(&stored.table_data)
    .bind(at_ms)
    .bind(at_ms)
    .bind(stored.version)
    .execute(conn)
    .await?;
    Ok(())
}
pub(in crate::campaign) async fn journal_entry_deleted(
    conn: &mut SqliteConnection,
    id: JournalEntryId,
) -> DbResult<()> {
    sqlx::query("DELETE FROM journal_entries WHERE id = ?")
        .bind(id.to_string())
        .execute(conn)
        .await?;
    Ok(())
}
pub(in crate::campaign) async fn journal_folder_created(
    conn: &mut SqliteConnection,
    folder: &JournalFolderDto,
) -> DbResult<()> {
    let stored = StoredJournalFolder::from_dto(folder)?;
    sqlx::query(
        "INSERT INTO journal_folders (id, parent_id, name, sort_order, version) \
         VALUES (?, ?, ?, ?, ?) \
         ON CONFLICT (id) DO UPDATE SET parent_id = excluded.parent_id, \
             name = excluded.name, sort_order = excluded.sort_order, \
             version = excluded.version",
    )
    .bind(&stored.id)
    .bind(&stored.parent_id)
    .bind(&stored.name)
    .bind(stored.sort_order)
    .bind(stored.version)
    .execute(conn)
    .await?;
    Ok(())
}
pub(in crate::campaign) async fn journal_folder_deleted(
    conn: &mut SqliteConnection,
    id: JournalFolderId,
) -> DbResult<()> {
    // Subfolders and entries go with it (ON DELETE CASCADE); the core sends their
    // deletions first anyway (ADR-0021).
    sqlx::query("DELETE FROM journal_folders WHERE id = ?")
        .bind(id.to_string())
        .execute(conn)
        .await?;
    Ok(())
}

/// Column representation shared by reads and writes.
#[derive(sqlx::FromRow)]
struct StoredJournalEntry {
    id: String,
    folder_id: Option<String>,
    title: String,
    markdown: String,
    sort_order: i64,
    visibility: String,
    players_can_edit: bool,
    author_user_id: Option<String>,
    table_data: Option<String>,
    version: i64,
}

impl StoredJournalEntry {
    fn from_dto(e: &JournalEntryDto) -> DbResult<Self> {
        Ok(Self {
            id: e.id.to_string(),
            folder_id: e.folder_id.map(|f| f.to_string()),
            title: e.title.clone(),
            markdown: e.markdown.clone(),
            sort_order: e.sort_order,
            visibility: enum_to_str(&e.visibility)?,
            players_can_edit: e.players_can_edit,
            author_user_id: e.author.map(|u| u.to_string()),
            table_data: e.table.as_ref().map(serde_json::to_string).transpose()?,
            version: e.version.0,
        })
    }

    fn into_dto(self) -> DbResult<JournalEntryDto> {
        Ok(JournalEntryDto {
            id: JournalEntryId(uuid_from_str("journal_entries.id", &self.id)?),
            folder_id: opt_uuid_from_str("journal_entries.folder_id", self.folder_id)?
                .map(JournalFolderId),
            title: self.title,
            markdown: self.markdown,
            sort_order: self.sort_order,
            visibility: enum_from_str("journal_entries.visibility", &self.visibility)?,
            players_can_edit: self.players_can_edit,
            author: opt_uuid_from_str("journal_entries.author_user_id", self.author_user_id)?
                .map(UserId),
            table: self
                .table_data
                .map(|json| serde_json::from_str(&json))
                .transpose()?,
            version: Version(self.version),
        })
    }
}

/// Column representation shared by reads and writes.
#[derive(sqlx::FromRow)]
struct StoredJournalFolder {
    id: String,
    parent_id: Option<String>,
    name: String,
    sort_order: i64,
    version: i64,
}

impl StoredJournalFolder {
    fn from_dto(folder: &JournalFolderDto) -> DbResult<Self> {
        Ok(Self {
            id: folder.id.to_string(),
            parent_id: folder.parent.map(|p| p.to_string()),
            name: folder.name.clone(),
            sort_order: folder.sort_order,
            version: folder.version.0,
        })
    }

    fn into_dto(self) -> DbResult<JournalFolderDto> {
        Ok(JournalFolderDto {
            id: JournalFolderId(uuid_from_str("journal_folders.id", &self.id)?),
            parent: opt_uuid_from_str("journal_folders.parent_id", self.parent_id)?
                .map(JournalFolderId),
            name: self.name,
            sort_order: self.sort_order,
            version: Version(self.version),
        })
    }
}
