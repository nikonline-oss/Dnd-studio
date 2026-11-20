//! Storage adapter for users.

use dnd_protocol::{UserDto, UserId};
use sqlx::{FromRow, SqliteConnection, SqlitePool};

use crate::codec::{enum_from_str, enum_to_str, uuid_from_str};
use crate::error::DbResult;

pub(in crate::campaign) async fn load_users(pool: &SqlitePool) -> DbResult<Vec<UserDto>> {
    let mut values = Vec::new();
    for row in sqlx::query("SELECT id, name, role FROM users ORDER BY id")
        .fetch_all(pool)
        .await?
    {
        let user = StoredUser::from_row(&row)?.into_dto()?;
        values.push(user);
    }
    Ok(values)
}
pub(in crate::campaign) async fn upsert_user(
    conn: &mut SqliteConnection,
    user: &UserDto,
    at_ms: i64,
) -> DbResult<()> {
    let stored = StoredUser::from_dto(user)?;
    sqlx::query(
        "INSERT INTO users (id, name, role, created_at) VALUES (?, ?, ?, ?)                  ON CONFLICT (id) DO UPDATE SET name = excluded.name, role = excluded.role,                      version = version + 1",
    )
    .bind(&stored.id)
    .bind(&stored.name)
    .bind(&stored.role)
    .bind(at_ms)
    .execute(conn)
    .await?;
    Ok(())
}

/// Column representation shared by reads and writes.
#[derive(sqlx::FromRow)]
struct StoredUser {
    id: String,
    name: String,
    role: String,
}

impl StoredUser {
    fn from_dto(user: &UserDto) -> DbResult<Self> {
        Ok(Self {
            id: user.id.to_string(),
            name: user.name.clone(),
            role: enum_to_str(&user.role)?,
        })
    }

    fn into_dto(self) -> DbResult<UserDto> {
        Ok(UserDto {
            id: UserId(uuid_from_str("users.id", &self.id)?),
            name: self.name,
            role: enum_from_str("users.role", &self.role)?,
        })
    }
}

pub(in crate::campaign) async fn create_local(
    conn: &mut SqliteConnection,
    gm: &crate::LocalUser,
    at_ms: i64,
) -> DbResult<()> {
    let stored = StoredUser::from_dto(&UserDto {
        id: gm.id,
        name: gm.name.clone(),
        role: gm.role,
    })?;
    sqlx::query("INSERT INTO users (id, name, role, created_at) VALUES (?, ?, ?, ?)")
        .bind(stored.id)
        .bind(stored.name)
        .bind(stored.role)
        .bind(at_ms)
        .execute(conn)
        .await?;
    Ok(())
}

pub(in crate::campaign) async fn find(pool: &SqlitePool, id: &str) -> DbResult<Option<UserDto>> {
    let row = sqlx::query("SELECT id, name, role FROM users WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    row.as_ref()
        .map(|row| StoredUser::from_row(row)?.into_dto())
        .transpose()
}
