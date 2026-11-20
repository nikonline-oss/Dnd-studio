//! Role-filtered history pagination and saved roll statistics.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;

use dnd_protocol::{ChatMessageDto, ChatMessageId, SessionId};
use serde::Deserialize;

use crate::app::App;
use crate::error::ApiError;

#[derive(Deserialize)]
pub struct ChatPage {
    before: Option<ChatMessageId>,
    limit: Option<u32>,
}

pub async fn roll_statistics(
    State(app): State<App>,
    Path(id): Path<SessionId>,
    headers: HeaderMap,
) -> Result<Json<Vec<dnd_protocol::RollStatisticsDto>>, ApiError> {
    let participant = app.participant(id, &headers).await?;
    let session = app.session(id).await?;
    let statistics = session
        .roll_statistics(participant.role)
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::internal)?;
    Ok(Json(statistics))
}

/// Older messages, oldest first. Hidden rolls count towards GM pages only.
pub async fn chat_history(
    State(app): State<App>,
    Path(id): Path<SessionId>,
    headers: HeaderMap,
    Query(page): Query<super::ChatPage>,
) -> Result<Json<Vec<ChatMessageDto>>, ApiError> {
    let participant = app.participant(id, &headers).await?;
    let session = app.session(id).await?;
    let limit = usize::try_from(page.limit.unwrap_or(50).min(200)).unwrap_or(200);
    let messages = session
        .chat_history(page.before, limit, participant.role)
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::internal)?;
    Ok(Json(messages))
}
