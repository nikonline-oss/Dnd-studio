//! Storage adapter for combat.

use dnd_protocol::{
    CharacterId, CombatDto, CombatId, CombatantDto, CombatantId, MapId, TokenId, Version,
};
use sqlx::{FromRow, SqliteConnection, SqlitePool};

use crate::codec::{opt_uuid_from_str, uuid_from_str};
use crate::error::DbResult;

pub(in crate::campaign) async fn load_combats(pool: &SqlitePool) -> DbResult<Vec<CombatDto>> {
    let mut values = Vec::new();
    for row in
        sqlx::query("SELECT id, map_id, round, turn_combatant_id, version FROM combats ORDER BY id")
            .fetch_all(pool)
            .await?
    {
        let combat = StoredCombat::from_row(&row)?.into_dto()?;
        values.push(combat);
    }
    Ok(values)
}
pub(in crate::campaign) async fn load_combatants(pool: &SqlitePool) -> DbResult<Vec<CombatantDto>> {
    let mut values = Vec::new();
    for row in sqlx::query(
        "SELECT id, combat_id, token_id, character_id, name, initiative, sort_order, version \
         FROM combatants ORDER BY id",
    )
    .fetch_all(pool)
    .await?
    {
        let combatant = StoredCombatant::from_row(&row)?.into_dto()?;
        values.push(combatant);
    }
    Ok(values)
}
pub(in crate::campaign) async fn upsert_combat(
    conn: &mut SqliteConnection,
    combat: &CombatDto,
) -> DbResult<()> {
    let stored = StoredCombat::from_dto(combat)?;
    sqlx::query(
        "INSERT INTO combats (id, map_id, round, turn_combatant_id, version) \
         VALUES (?, ?, ?, ?, ?) \
         ON CONFLICT (id) DO UPDATE SET round = excluded.round, \
             turn_combatant_id = excluded.turn_combatant_id, version = excluded.version",
    )
    .bind(&stored.id)
    .bind(&stored.map_id)
    .bind(stored.round)
    .bind(&stored.turn_combatant_id)
    .bind(stored.version)
    .execute(conn)
    .await?;
    Ok(())
}
pub(in crate::campaign) async fn combat_ended(
    conn: &mut SqliteConnection,
    id: CombatId,
) -> DbResult<()> {
    // Combatants go with it (ON DELETE CASCADE).
    sqlx::query("DELETE FROM combats WHERE id = ?")
        .bind(id.to_string())
        .execute(conn)
        .await?;
    Ok(())
}
pub(in crate::campaign) async fn upsert_combatant(
    conn: &mut SqliteConnection,
    combatant: &CombatantDto,
) -> DbResult<()> {
    let stored = StoredCombatant::from_dto(combatant)?;
    sqlx::query(
        "INSERT INTO combatants (id, combat_id, token_id, character_id, name, initiative, \
             sort_order, version) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?) \
         ON CONFLICT (id) DO UPDATE SET token_id = excluded.token_id, \
             character_id = excluded.character_id, name = excluded.name, \
             initiative = excluded.initiative, sort_order = excluded.sort_order, \
             version = excluded.version",
    )
    .bind(&stored.id)
    .bind(&stored.combat_id)
    .bind(&stored.token_id)
    .bind(&stored.character_id)
    .bind(&stored.name)
    .bind(stored.initiative)
    .bind(stored.sort_order)
    .bind(stored.version)
    .execute(conn)
    .await?;
    Ok(())
}
pub(in crate::campaign) async fn combatant_removed(
    conn: &mut SqliteConnection,
    id: CombatantId,
) -> DbResult<()> {
    sqlx::query("DELETE FROM combatants WHERE id = ?")
        .bind(id.to_string())
        .execute(conn)
        .await?;
    Ok(())
}

/// Column representation shared by reads and writes.
#[derive(sqlx::FromRow)]
struct StoredCombat {
    id: String,
    map_id: String,
    round: i64,
    turn_combatant_id: Option<String>,
    version: i64,
}

impl StoredCombat {
    fn from_dto(combat: &CombatDto) -> DbResult<Self> {
        Ok(Self {
            id: combat.id.to_string(),
            map_id: combat.map_id.to_string(),
            round: combat.round,
            turn_combatant_id: combat.turn.map(|t| t.to_string()),
            version: combat.version.0,
        })
    }

    fn into_dto(self) -> DbResult<CombatDto> {
        Ok(CombatDto {
            id: CombatId(uuid_from_str("combats.id", &self.id)?),
            map_id: MapId(uuid_from_str("combats.map_id", &self.map_id)?),
            round: self.round,
            turn: opt_uuid_from_str("combats.turn_combatant_id", self.turn_combatant_id)?
                .map(CombatantId),
            version: Version(self.version),
        })
    }
}

/// Column representation shared by reads and writes.
#[derive(sqlx::FromRow)]
struct StoredCombatant {
    id: String,
    combat_id: String,
    token_id: Option<String>,
    character_id: Option<String>,
    name: String,
    initiative: Option<i64>,
    sort_order: i64,
    version: i64,
}

impl StoredCombatant {
    fn from_dto(combatant: &CombatantDto) -> DbResult<Self> {
        Ok(Self {
            id: combatant.id.to_string(),
            combat_id: combatant.combat_id.to_string(),
            token_id: combatant.token_id.map(|t| t.to_string()),
            character_id: combatant.character_id.map(|c| c.to_string()),
            name: combatant.name.clone(),
            initiative: combatant.initiative,
            sort_order: combatant.sort_order,
            version: combatant.version.0,
        })
    }

    fn into_dto(self) -> DbResult<CombatantDto> {
        Ok(CombatantDto {
            id: CombatantId(uuid_from_str("combatants.id", &self.id)?),
            combat_id: CombatId(uuid_from_str("combatants.combat_id", &self.combat_id)?),
            token_id: opt_uuid_from_str("combatants.token_id", self.token_id)?.map(TokenId),
            character_id: opt_uuid_from_str("combatants.character_id", self.character_id)?
                .map(CharacterId),
            name: self.name,
            initiative: self.initiative,
            sort_order: self.sort_order,
            version: Version(self.version),
        })
    }
}
