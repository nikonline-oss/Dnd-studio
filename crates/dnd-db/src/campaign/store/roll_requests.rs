//! Storage adapter for roll_requests.

use dnd_protocol::RollRequestDto;
use sqlx::{SqliteConnection, SqlitePool};

use crate::error::DbResult;

pub(in crate::campaign) async fn load_roll_requests(
    pool: &SqlitePool,
) -> DbResult<Vec<RollRequestDto>> {
    super::json::load(pool, "SELECT dto FROM roll_requests ORDER BY id").await
}

pub(in crate::campaign) async fn upsert_request(
    conn: &mut SqliteConnection,
    request: &RollRequestDto,
) -> DbResult<()> {
    super::json::upsert_versioned(
        conn,
        "INSERT INTO roll_requests (id, dto, version) VALUES (?, ?, ?) \
         ON CONFLICT (id) DO UPDATE SET dto = excluded.dto, version = excluded.version",
        request.id,
        request,
        request.version,
    )
    .await
}
