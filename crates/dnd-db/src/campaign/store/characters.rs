//! Storage adapter for characters.

use dnd_protocol::{CharacterDto, CharacterId};
use sqlx::{FromRow, SqliteConnection, SqlitePool};

use crate::error::DbResult;

pub(in crate::campaign) async fn load_characters(pool: &SqlitePool) -> DbResult<Vec<CharacterDto>> {
    let mut values = Vec::new();
    for row in sqlx::query(
        "SELECT id, kind, name, owner_user_id, status, sheet_data, conditions, version \
         FROM characters ORDER BY id",
    )
    .fetch_all(pool)
    .await?
    {
        let character =
            crate::character_store::StoredCharacter::from_row(&row)?.into_character()?;
        values.push(character);
    }
    Ok(values)
}
pub(in crate::campaign) async fn upsert_character(
    conn: &mut SqliteConnection,
    c: &CharacterDto,
) -> DbResult<()> {
    let stored = crate::character_store::StoredCharacter::from_character(c)?;
    sqlx::query(
        "INSERT INTO characters (id, kind, name, owner_user_id, status, sheet_data, conditions, \
     version) VALUES (?, ?, ?, ?, ?, ?, ?, ?) \
     ON CONFLICT (id) DO UPDATE SET \
         kind = excluded.kind, name = excluded.name, owner_user_id = excluded.owner_user_id, \
         status = excluded.status, sheet_data = excluded.sheet_data, \
         conditions = excluded.conditions, version = excluded.version",
    )
    .bind(&stored.id)
    .bind(&stored.kind)
    .bind(&stored.name)
    .bind(&stored.owner)
    .bind(&stored.status)
    .bind(&stored.sheet)
    .bind(&stored.conditions)
    .bind(stored.version)
    .execute(conn)
    .await?;
    Ok(())
}
pub(in crate::campaign) async fn character_deleted(
    conn: &mut SqliteConnection,
    id: CharacterId,
) -> DbResult<()> {
    sqlx::query("DELETE FROM characters WHERE id = ?")
        .bind(id.to_string())
        .execute(conn)
        .await?;
    Ok(())
}
