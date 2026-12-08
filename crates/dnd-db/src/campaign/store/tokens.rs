//! Storage adapter for tokens.

use dnd_protocol::{CharacterId, MapId, TokenDisposition, TokenDto, TokenId, TokenLayer, Version};
use sqlx::{FromRow, SqliteConnection, SqlitePool};

use crate::codec::{enum_from_str, enum_to_str, opt_uuid_from_str, uuid_from_str};
use crate::error::DbResult;

pub(in crate::campaign) async fn load_tokens(pool: &SqlitePool) -> DbResult<Vec<TokenDto>> {
    let mut values = Vec::new();
    for row in sqlx::query("SELECT * FROM tokens ORDER BY id")
        .fetch_all(pool)
        .await?
    {
        let token = StoredToken::from_row(&row)?.into_dto()?;
        values.push(token);
    }
    Ok(values)
}
pub(in crate::campaign) async fn upsert_token(
    conn: &mut SqliteConnection,
    token: &TokenDto,
) -> DbResult<()> {
    let stored = StoredToken::from_dto(token)?;
    sqlx::query(
        "INSERT INTO tokens (id, map_id, character_id, asset_id, name, x, y, rotation, scale, \
         layer, disposition, visible, inspector, version) \
     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
     ON CONFLICT (id) DO UPDATE SET \
         map_id = excluded.map_id, character_id = excluded.character_id, \
         asset_id = excluded.asset_id, name = excluded.name, x = excluded.x, y = excluded.y, \
         rotation = excluded.rotation, scale = excluded.scale, layer = excluded.layer, \
         disposition = excluded.disposition, visible = excluded.visible, \
         inspector = excluded.inspector, version = excluded.version",
    )
    .bind(&stored.id)
    .bind(&stored.map_id)
    .bind(&stored.character_id)
    .bind(&stored.asset_id)
    .bind(&stored.name)
    .bind(stored.x)
    .bind(stored.y)
    .bind(stored.rotation)
    .bind(stored.scale)
    .bind(&stored.layer)
    .bind(&stored.disposition)
    .bind(stored.visible)
    .bind(&stored.inspector)
    .bind(stored.version)
    .execute(conn)
    .await?;
    Ok(())
}

pub(in crate::campaign) async fn token_moved(
    conn: &mut SqliteConnection,
    id: TokenId,
    x: i64,
    y: i64,
) -> DbResult<()> {
    sqlx::query("UPDATE tokens SET x = ?, y = ? WHERE id = ?")
        .bind(x)
        .bind(y)
        .bind(id.to_string())
        .execute(conn)
        .await?;
    Ok(())
}
pub(in crate::campaign) async fn token_deleted(
    conn: &mut SqliteConnection,
    id: TokenId,
) -> DbResult<()> {
    // Effects have no FK to tokens (ADR-0024), so they are removed explicitly first.
    sqlx::query("DELETE FROM token_effects WHERE json_extract(dto, '$.token') = ?")
        .bind(id.to_string())
        .execute(&mut *conn)
        .await?;
    sqlx::query("DELETE FROM tokens WHERE id = ?")
        .bind(id.to_string())
        .execute(conn)
        .await?;
    Ok(())
}

/// Column representation shared by reads and writes.
#[derive(sqlx::FromRow)]
struct StoredToken {
    id: String,
    map_id: String,
    character_id: Option<String>,
    asset_id: Option<String>,
    name: String,
    x: i64,
    y: i64,
    rotation: f64,
    scale: f64,
    layer: String,
    disposition: String,
    visible: bool,
    inspector: Option<String>,
    version: i64,
}

impl StoredToken {
    fn from_dto(token: &TokenDto) -> DbResult<Self> {
        Ok(Self {
            id: token.id.to_string(),
            map_id: token.map_id.to_string(),
            character_id: token.character_id.map(|c| c.to_string()),
            asset_id: token.asset_id.map(|a| a.to_string()),
            name: token.name.clone(),
            x: token.x,
            y: token.y,
            rotation: token.rotation,
            scale: token.scale,
            layer: enum_to_str(&token.layer)?,
            disposition: enum_to_str(&token.disposition)?,
            visible: token.visible,
            inspector: token
                .inspector
                .as_ref()
                .map(serde_json::to_string)
                .transpose()?,
            version: token.version.0,
        })
    }

    fn into_dto(self) -> DbResult<TokenDto> {
        Ok(TokenDto {
            id: TokenId(uuid_from_str("tokens.id", &self.id)?),
            map_id: MapId(uuid_from_str("tokens.map_id", &self.map_id)?),
            character_id: opt_uuid_from_str("tokens.character_id", self.character_id)?
                .map(CharacterId),
            asset_id: opt_uuid_from_str("tokens.asset_id", self.asset_id)?
                .map(dnd_protocol::AssetId),
            name: self.name,
            x: self.x,
            y: self.y,
            rotation: self.rotation,
            scale: self.scale,
            layer: enum_from_str::<TokenLayer>("tokens.layer", &self.layer)?,
            disposition: enum_from_str::<TokenDisposition>(
                "tokens.disposition",
                &self.disposition,
            )?,
            visible: self.visible,
            inspector: self
                .inspector
                .map(|value| serde_json::from_str(&value))
                .transpose()?,
            version: Version(self.version),
        })
    }
}
