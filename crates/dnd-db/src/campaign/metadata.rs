//! Campaign metadata and its legacy defaults.

use dnd_protocol::{CampaignMeta, Version};
use sqlx::{SqliteConnection, SqlitePool};

use super::{CampaignDb, LocalUser};
use crate::error::{DbError, DbResult};

pub(super) const META_NAME: &str = "campaign.name";
pub(super) const META_DESCRIPTION: &str = "campaign.description";
pub(super) const META_TOKEN_INSPECTOR: &str = "campaign.token_inspector";
pub(super) const META_ITEM_STATES: &str = "campaign.item_states";
pub(super) const META_VISIBILITY: &str = "campaign.visibility";
pub(super) const META_VERSION: &str = "campaign.version";
pub(super) const META_LOCAL_USER: &str = "local.user_id";
/// The campaign's system plugin (ADR-0023); empty for none.
pub(super) const META_SYSTEM_PLUGIN: &str = "campaign.system_plugin";

impl CampaignDb {
    /// The campaign owner on this machine.
    pub async fn local_user(&self) -> DbResult<Option<LocalUser>> {
        let Some(id) = get_meta(&self.pool, META_LOCAL_USER).await? else {
            return Ok(None);
        };
        Ok(super::store::users::find(&self.pool, &id)
            .await?
            .map(|user| LocalUser {
                id: user.id,
                name: user.name,
                role: user.role,
            }))
    }
}

pub(super) async fn load(pool: &SqlitePool) -> DbResult<CampaignMeta> {
    Ok(CampaignMeta {
        game_clock: get_meta(pool, "game_clock")
            .await?
            .map(|value| serde_json::from_str(&value))
            .transpose()?
            .unwrap_or_default(),
        name: get_meta(pool, META_NAME).await?.unwrap_or_default(),
        description: get_meta(pool, META_DESCRIPTION).await?.unwrap_or_default(),
        token_inspector: get_meta(pool, META_TOKEN_INSPECTOR)
            .await?
            .map(|value| serde_json::from_str(&value))
            .transpose()?
            .unwrap_or_else(dnd_protocol::TokenInspectorPolicy::base),
        item_states: get_meta(pool, META_ITEM_STATES)
            .await?
            .map(|value| serde_json::from_str(&value))
            .transpose()?
            .unwrap_or_default(),
        visibility: get_meta(pool, META_VISIBILITY)
            .await?
            .map(|value| serde_json::from_str(&value))
            .transpose()?
            .unwrap_or_default(),
        version: Version(
            get_meta(pool, META_VERSION)
                .await?
                .map(|v| {
                    v.parse::<i64>().map_err(|e| DbError::InvalidData {
                        column: "campaign_meta.value",
                        details: e.to_string(),
                    })
                })
                .transpose()?
                .unwrap_or(1),
        ),
    })
}

pub(super) async fn write_campaign_meta(
    conn: &mut SqliteConnection,
    campaign: &CampaignMeta,
) -> DbResult<()> {
    set_meta(
        conn,
        "game_clock",
        &serde_json::to_string(&campaign.game_clock)?,
    )
    .await?;
    set_meta(conn, META_NAME, &campaign.name).await?;
    set_meta(conn, META_DESCRIPTION, &campaign.description).await?;
    if campaign.token_inspector.is_base() {
        // The base policy is the absence of the key: a campaign created before ADR-0061 and one
        // that never changed the policy look the same.
        sqlx::query("DELETE FROM campaign_meta WHERE key = ?")
            .bind(META_TOKEN_INSPECTOR)
            .execute(&mut *conn)
            .await?;
    } else {
        set_meta(
            conn,
            META_TOKEN_INSPECTOR,
            &serde_json::to_string(&campaign.token_inspector)?,
        )
        .await?;
    }
    if campaign.item_states.is_empty() {
        // The built-in states are the absence of the key (ADR-0062).
        sqlx::query("DELETE FROM campaign_meta WHERE key = ?")
            .bind(META_ITEM_STATES)
            .execute(&mut *conn)
            .await?;
    } else {
        set_meta(
            conn,
            META_ITEM_STATES,
            &serde_json::to_string(&campaign.item_states)?,
        )
        .await?;
    }
    if campaign.visibility == Default::default() {
        // No switches means the system's own defaults (ADR-0063).
        sqlx::query("DELETE FROM campaign_meta WHERE key = ?")
            .bind(META_VISIBILITY)
            .execute(&mut *conn)
            .await?;
    } else {
        set_meta(
            conn,
            META_VISIBILITY,
            &serde_json::to_string(&campaign.visibility)?,
        )
        .await?;
    }
    set_meta(conn, META_VERSION, &campaign.version.0.to_string()).await
}

pub(super) async fn get_meta<'e, E>(executor: E, key: &str) -> DbResult<Option<String>>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    Ok(
        sqlx::query_scalar("SELECT value FROM campaign_meta WHERE key = ?")
            .bind(key)
            .fetch_optional(executor)
            .await?,
    )
}

pub(super) async fn set_meta(conn: &mut SqliteConnection, key: &str, value: &str) -> DbResult<()> {
    sqlx::query(
        "INSERT INTO campaign_meta (key, value) VALUES (?, ?) \
     ON CONFLICT (key) DO UPDATE SET value = excluded.value",
    )
    .bind(key)
    .bind(value)
    .execute(conn)
    .await?;
    Ok(())
}
