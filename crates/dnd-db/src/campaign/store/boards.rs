//! Storage adapter for boards.

use dnd_protocol::{BoardDto, BoardEdgeDto, BoardEdgeId, BoardId, BoardNodeDto, BoardNodeId};
use sqlx::{SqliteConnection, SqlitePool};

use crate::error::DbResult;

pub(in crate::campaign) async fn load_boards(pool: &SqlitePool) -> DbResult<Vec<BoardDto>> {
    super::json::load(pool, "SELECT dto FROM boards ORDER BY id").await
}
pub(in crate::campaign) async fn load_board_nodes(
    pool: &SqlitePool,
) -> DbResult<Vec<BoardNodeDto>> {
    super::json::load(pool, "SELECT dto FROM board_nodes ORDER BY id").await
}
pub(in crate::campaign) async fn load_board_edges(
    pool: &SqlitePool,
) -> DbResult<Vec<BoardEdgeDto>> {
    super::json::load(pool, "SELECT dto FROM board_edges ORDER BY id").await
}
pub(in crate::campaign) async fn upsert_node(
    conn: &mut SqliteConnection,
    node: &BoardNodeDto,
) -> DbResult<()> {
    sqlx::query(
    "INSERT INTO board_nodes (id, board_id, dto, version) VALUES (?, ?, ?, ?)          ON CONFLICT (id) DO UPDATE SET dto = excluded.dto, version = excluded.version",
)
.bind(node.id.to_string())
.bind(node.board_id.to_string())
.bind(serde_json::to_string(node)?)
.bind(node.version.0)
.execute(conn)
.await?;
    Ok(())
}
pub(in crate::campaign) async fn upsert_board(
    conn: &mut SqliteConnection,
    board: &BoardDto,
) -> DbResult<()> {
    sqlx::query(
        "INSERT INTO boards (id, sort_order, dto, version) VALUES (?, ?, ?, ?)                  ON CONFLICT (id) DO UPDATE SET sort_order = excluded.sort_order,                      dto = excluded.dto, version = excluded.version",
    )
    .bind(board.id.to_string())
    .bind(board.sort_order)
    .bind(serde_json::to_string(board)?)
    .bind(board.version.0)
    .execute(conn)
    .await?;
    Ok(())
}
pub(in crate::campaign) async fn board_deleted(
    conn: &mut SqliteConnection,
    id: BoardId,
) -> DbResult<()> {
    // Nodes and edges go with it (ON DELETE CASCADE); the core deletes them first anyway.
    sqlx::query("DELETE FROM boards WHERE id = ?")
        .bind(id.to_string())
        .execute(conn)
        .await?;
    Ok(())
}
pub(in crate::campaign) async fn board_node_moved(
    conn: &mut SqliteConnection,
    id: BoardNodeId,
    x: i64,
    y: i64,
) -> DbResult<()> {
    sqlx::query("UPDATE board_nodes SET dto = json_set(dto, '$.x', ?, '$.y', ?) WHERE id = ?")
        .bind(x)
        .bind(y)
        .bind(id.to_string())
        .execute(conn)
        .await?;
    Ok(())
}
pub(in crate::campaign) async fn board_node_deleted(
    conn: &mut SqliteConnection,
    id: BoardNodeId,
) -> DbResult<()> {
    sqlx::query("DELETE FROM board_nodes WHERE id = ?")
        .bind(id.to_string())
        .execute(conn)
        .await?;
    Ok(())
}
pub(in crate::campaign) async fn upsert_edge(
    conn: &mut SqliteConnection,
    edge: &BoardEdgeDto,
) -> DbResult<()> {
    sqlx::query(
        "INSERT INTO board_edges (id, board_id, from_id, to_id, dto, version)                  VALUES (?, ?, ?, ?, ?, ?)                  ON CONFLICT (id) DO UPDATE SET dto = excluded.dto, version = excluded.version",
    )
    .bind(edge.id.to_string())
    .bind(edge.board_id.to_string())
    .bind(edge.from.to_string())
    .bind(edge.to.to_string())
    .bind(serde_json::to_string(edge)?)
    .bind(edge.version.0)
    .execute(conn)
    .await?;
    Ok(())
}
pub(in crate::campaign) async fn board_edge_deleted(
    conn: &mut SqliteConnection,
    id: BoardEdgeId,
) -> DbResult<()> {
    sqlx::query("DELETE FROM board_edges WHERE id = ?")
        .bind(id.to_string())
        .execute(conn)
        .await?;
    Ok(())
}
