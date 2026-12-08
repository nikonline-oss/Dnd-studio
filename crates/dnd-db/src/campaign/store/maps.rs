//! Storage adapter for maps.

use dnd_protocol::{FogDto, FogOp, Grid, GridKind, MapDto, MapId, Version, ZoneDto, ZoneId};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Row, SqliteConnection, SqlitePool};

use crate::codec::{enum_from_str, enum_to_str, opt_uuid_from_str, uuid_from_str};
use crate::error::{DbError, DbResult};

/// Initial coverage and ordered operations in maps.fog; NULL means no fog.
#[derive(Debug, Serialize, Deserialize)]
struct StoredFog {
    covered: bool,
    ops: Vec<FogOp>,
}

pub(in crate::campaign) async fn load_maps(
    pool: &SqlitePool,
) -> DbResult<Vec<(MapDto, Option<FogDto>)>> {
    let mut values = Vec::new();
    for row in sqlx::query("SELECT * FROM maps ORDER BY id")
        .fetch_all(pool)
        .await?
    {
        let map = StoredMap::from_row(&row)?.into_dto()?;
        let mut fog = None;
        if let Some(fog_json) = row.try_get::<Option<String>, _>("fog")? {
            let stored: StoredFog =
                serde_json::from_str(&fog_json).map_err(|e| DbError::InvalidData {
                    column: "maps.fog",
                    details: e.to_string(),
                })?;
            fog = Some(FogDto {
                map_id: map.id,
                covered: stored.covered,
                ops: stored.ops,
            });
        }
        values.push((map, fog));
    }
    Ok(values)
}
pub(in crate::campaign) async fn load_zones(pool: &SqlitePool) -> DbResult<Vec<ZoneDto>> {
    super::json::load(pool, "SELECT dto FROM zones ORDER BY id").await
}
pub(in crate::campaign) async fn upsert_map(
    conn: &mut SqliteConnection,
    map: &MapDto,
) -> DbResult<()> {
    let stored = StoredMap::from_dto(map)?;
    sqlx::query(
        "INSERT INTO maps (id, name, description, background_asset_id, width, height, grid_kind, \
         grid_cell_size, grid_offset_x, grid_offset_y, visible_to_players, version) \
     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
     ON CONFLICT (id) DO UPDATE SET \
         name = excluded.name, description = excluded.description, \
         background_asset_id = excluded.background_asset_id, \
         grid_kind = excluded.grid_kind, grid_cell_size = excluded.grid_cell_size, \
         grid_offset_x = excluded.grid_offset_x, grid_offset_y = excluded.grid_offset_y, \
         visible_to_players = excluded.visible_to_players, version = excluded.version",
    )
    .bind(&stored.id)
    .bind(&stored.name)
    .bind(&stored.description)
    .bind(&stored.background_asset_id)
    .bind(stored.width)
    .bind(stored.height)
    .bind(&stored.grid_kind)
    .bind(stored.grid_cell_size)
    .bind(stored.grid_offset_x)
    .bind(stored.grid_offset_y)
    .bind(stored.visible_to_players)
    .bind(stored.version)
    .execute(conn)
    .await?;
    Ok(())
}

pub(in crate::campaign) async fn fog_applied(
    conn: &mut SqliteConnection,
    map_id: MapId,
    op: &FogOp,
) -> DbResult<()> {
    // Appends in place; a map that never had fog starts clear (ADR-0019).
    sqlx::query(
        "UPDATE maps SET fog = json_insert(\
             COALESCE(fog, '{\"covered\":false,\"ops\":[]}'), '$.ops[#]', json(?)) \
         WHERE id = ?",
    )
    .bind(serde_json::to_string(op)?)
    .bind(map_id.to_string())
    .execute(conn)
    .await?;
    Ok(())
}
pub(in crate::campaign) async fn fog_reset(
    conn: &mut SqliteConnection,
    map_id: MapId,
    covered: bool,
) -> DbResult<()> {
    let fog = StoredFog {
        covered,
        ops: Vec::new(),
    };
    sqlx::query("UPDATE maps SET fog = ? WHERE id = ?")
        .bind(serde_json::to_string(&fog)?)
        .bind(map_id.to_string())
        .execute(conn)
        .await?;
    Ok(())
}
pub(in crate::campaign) async fn map_deleted(
    conn: &mut SqliteConnection,
    id: MapId,
) -> DbResult<()> {
    // The map's tokens cascade away in SQLite; their effects have no FK (ADR-0024 stores them as
    // bare DTOs), so remove them first, like the core's evolve does.
    sqlx::query(
        "DELETE FROM token_effects WHERE json_extract(dto, '$.token') IN \
         (SELECT id FROM tokens WHERE map_id = ?)",
    )
    .bind(id.to_string())
    .execute(&mut *conn)
    .await?;
    sqlx::query("DELETE FROM maps WHERE id = ?")
        .bind(id.to_string())
        .execute(conn)
        .await?;
    Ok(())
}
pub(in crate::campaign) async fn zone_created(
    conn: &mut SqliteConnection,
    zone: &ZoneDto,
) -> DbResult<()> {
    sqlx::query(
        "INSERT INTO zones (id, map_id, dto, version) VALUES (?, ?, ?, ?)                  ON CONFLICT (id) DO UPDATE SET dto = excluded.dto, version = excluded.version",
    )
    .bind(zone.id.to_string())
    .bind(zone.map_id.to_string())
    .bind(serde_json::to_string(zone)?)
    .bind(zone.version.0)
    .execute(conn)
    .await?;
    Ok(())
}
pub(in crate::campaign) async fn zone_deleted(
    conn: &mut SqliteConnection,
    id: ZoneId,
) -> DbResult<()> {
    sqlx::query("DELETE FROM zones WHERE id = ?")
        .bind(id.to_string())
        .execute(conn)
        .await?;
    Ok(())
}

/// Column representation shared by reads and writes.
#[derive(sqlx::FromRow)]
struct StoredMap {
    id: String,
    name: String,
    description: String,
    background_asset_id: Option<String>,
    width: i64,
    height: i64,
    grid_kind: String,
    grid_cell_size: f64,
    grid_offset_x: f64,
    grid_offset_y: f64,
    visible_to_players: bool,
    version: i64,
}

impl StoredMap {
    fn from_dto(map: &MapDto) -> DbResult<Self> {
        Ok(Self {
            id: map.id.to_string(),
            name: map.name.clone(),
            description: map.description.clone(),
            background_asset_id: map.background_asset_id.map(|a| a.to_string()),
            width: map.width,
            height: map.height,
            grid_kind: enum_to_str(&map.grid.kind)?,
            grid_cell_size: map.grid.cell_size,
            grid_offset_x: map.grid.offset_x,
            grid_offset_y: map.grid.offset_y,
            visible_to_players: map.visible_to_players,
            version: map.version.0,
        })
    }

    fn into_dto(self) -> DbResult<MapDto> {
        Ok(MapDto {
            id: MapId(uuid_from_str("maps.id", &self.id)?),
            name: self.name,
            description: self.description,
            background_asset_id: opt_uuid_from_str(
                "maps.background_asset_id",
                self.background_asset_id,
            )?
            .map(dnd_protocol::AssetId),
            width: self.width,
            height: self.height,
            grid: Grid {
                kind: enum_from_str::<GridKind>("maps.grid_kind", &self.grid_kind)?,
                cell_size: self.grid_cell_size,
                offset_x: self.grid_offset_x,
                offset_y: self.grid_offset_y,
            },
            visible_to_players: self.visible_to_players,
            version: Version(self.version),
        })
    }
}
