//! Storage adapter for effects.

use dnd_protocol::{EffectId, TokenEffectDto};
use sqlx::{SqliteConnection, SqlitePool};

use crate::error::DbResult;

pub(in crate::campaign) async fn load_effects(pool: &SqlitePool) -> DbResult<Vec<TokenEffectDto>> {
    super::json::load(pool, "SELECT dto FROM token_effects ORDER BY id").await
}

pub(in crate::campaign) async fn upsert_effect(
    conn: &mut SqliteConnection,
    effect: &TokenEffectDto,
) -> DbResult<()> {
    super::json::upsert_versioned(
        conn,
        "INSERT INTO token_effects (id, dto, version) VALUES (?, ?, ?) \
         ON CONFLICT (id) DO UPDATE SET dto = excluded.dto, version = excluded.version",
        effect.id,
        effect,
        effect.version,
    )
    .await
}

pub(in crate::campaign) async fn token_effect_removed(
    conn: &mut SqliteConnection,
    id: EffectId,
) -> DbResult<()> {
    sqlx::query("DELETE FROM token_effects WHERE id = ?")
        .bind(id.to_string())
        .execute(conn)
        .await?;
    Ok(())
}
