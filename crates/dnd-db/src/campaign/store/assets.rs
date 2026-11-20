//! Storage adapter for assets.

use dnd_protocol::{AssetDto, AssetId, AssetTileDto, AssetUsage, LibraryFolderId, Version};
use sqlx::{FromRow, SqliteConnection, SqlitePool};

use crate::codec::{enum_from_str, enum_to_str, opt_uuid_from_str, uuid_from_str};
use crate::error::{DbError, DbResult};

pub(in crate::campaign) async fn load_assets(pool: &SqlitePool) -> DbResult<Vec<AssetDto>> {
    let mut values = Vec::new();
    for row in sqlx::query(
        "SELECT id, type, usage, sha256, mime, size_bytes, original_name, width, height, \
         display_sha256, thumbnail_sha256, tiles, folder_id, version FROM assets ORDER BY id",
    )
    .fetch_all(pool)
    .await?
    {
        let asset = StoredAsset::from_row(&row)?.into_dto()?;
        values.push(asset);
    }
    Ok(values)
}
pub(in crate::campaign) async fn insert_asset(
    conn: &mut SqliteConnection,
    a: &AssetDto,
    at_ms: i64,
) -> DbResult<()> {
    let stored = StoredAsset::from_dto(a)?;
    sqlx::query(
        "INSERT INTO assets (id, type, usage, sha256, mime, size_bytes, original_name, width, \
         height, display_sha256, thumbnail_sha256, tiles, folder_id, created_at, version) \
     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&stored.id)
    .bind(&stored.asset_type)
    // The `usage` CHECK knows only images (see migration 0016).
    .bind(&stored.usage)
    .bind(&stored.sha256)
    .bind(&stored.mime)
    .bind(stored.size_bytes)
    .bind(&stored.original_name)
    .bind(stored.width)
    .bind(stored.height)
    .bind(&stored.display_sha256)
    .bind(&stored.thumbnail_sha256)
    .bind(&stored.tiles)
    .bind(&stored.folder_id)
    .bind(at_ms)
    .bind(stored.version)
    .execute(conn)
    .await?;
    Ok(())
}
pub(in crate::campaign) async fn asset_updated(
    conn: &mut SqliteConnection,
    asset: &AssetDto,
) -> DbResult<()> {
    sqlx::query("UPDATE assets SET folder_id = ?, original_name = ?, version = ? WHERE id = ?")
        .bind(asset.folder_id.map(|f| f.to_string()))
        .bind(&asset.original_name)
        .bind(asset.version.0)
        .bind(asset.id.to_string())
        .execute(conn)
        .await?;
    Ok(())
}

/// Column representation shared by reads and writes.
#[derive(sqlx::FromRow)]
struct StoredAsset {
    id: String,
    #[sqlx(rename = "type")]
    asset_type: String,
    usage: String,
    sha256: String,
    mime: String,
    size_bytes: i64,
    original_name: Option<String>,
    width: i64,
    height: i64,
    display_sha256: Option<String>,
    thumbnail_sha256: Option<String>,
    tiles: String,
    folder_id: Option<String>,
    version: i64,
}

impl StoredAsset {
    fn from_dto(a: &AssetDto) -> DbResult<Self> {
        Ok(Self {
            id: a.id.to_string(),
            asset_type: if a.usage == AssetUsage::Audio {
                "audio".into()
            } else {
                "image".into()
            },
            usage: if a.usage == AssetUsage::Audio {
                "token".to_owned()
            } else {
                enum_to_str(&a.usage)?
            },
            sha256: a.sha256.clone(),
            mime: a.mime.clone(),
            size_bytes: a.size_bytes,
            original_name: a.original_name.clone(),
            width: i64::from(a.width),
            height: i64::from(a.height),
            display_sha256: a.display_sha256.clone(),
            thumbnail_sha256: Some(a.thumbnail_sha256.clone()),
            tiles: serde_json::to_string(&a.tiles)?,
            folder_id: a.folder_id.map(|f| f.to_string()),
            version: a.version.0,
        })
    }

    fn into_dto(self) -> DbResult<AssetDto> {
        let size = |value: i64, column: &'static str| -> DbResult<u32> {
            u32::try_from(value).map_err(|e| DbError::InvalidData {
                column,
                details: e.to_string(),
            })
        };
        Ok(AssetDto {
            id: AssetId(uuid_from_str("assets.id", &self.id)?),
            // Audio rows are told apart by `type` (migration 0016).
            usage: if self.asset_type == "audio" {
                AssetUsage::Audio
            } else {
                enum_from_str("assets.usage", &self.usage)?
            },
            sha256: self.sha256,
            mime: self.mime,
            size_bytes: self.size_bytes,
            original_name: self.original_name,
            width: size(self.width, "width")?,
            height: size(self.height, "height")?,
            display_sha256: self.display_sha256,
            thumbnail_sha256: self.thumbnail_sha256.unwrap_or_default(),
            tiles: serde_json::from_str::<Vec<AssetTileDto>>(&self.tiles)?,
            folder_id: opt_uuid_from_str("assets.folder_id", self.folder_id)?.map(LibraryFolderId),
            version: Version(self.version),
        })
    }
}
