//! Session facts, stop and export with their existing access rules.

use std::path::PathBuf;

use axum::Json;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use dnd_db::SessionState;
use dnd_protocol::{PROTOCOL_VERSION, Role, SessionId};
use serde::{Deserialize, Serialize};

use crate::app::App;
use crate::error::ApiError;
use crate::now_ms;

use crate::session::SessionHandle;

#[derive(Debug, Serialize, Deserialize)]
pub struct SessionInfo {
    pub session_id: SessionId,
    pub name: String,
    pub state: SessionState,
    pub protocol: u32,
}

/// `GET /api/sessions/{id}`: public facts for the connect screen.
pub async fn session_info(
    State(app): State<App>,
    Path(id): Path<SessionId>,
) -> Result<Json<SessionInfo>, ApiError> {
    let row = app.row(id).await?;
    Ok(Json(SessionInfo {
        session_id: id,
        name: row.name,
        state: row.state,
        protocol: PROTOCOL_VERSION,
    }))
}

/// `POST /api/sessions/{id}/stop` (GM): closes the session; connections end.
pub async fn stop_session(
    State(app): State<App>,
    Path(id): Path<SessionId>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let participant = app.participant(id, &headers).await?;
    if participant.role != Role::Gm {
        return Err(ApiError::forbidden());
    }
    let row = app.row(id).await?;
    if row.state == SessionState::Active {
        app.unload(id, crate::session::SESSION_CLOSED).await;
        let now = now_ms();
        app.db
            .set_session_state(id, SessionState::Stopped, now)
            .await?;
        app.db
            .audit(
                Some(id),
                "gm",
                "session_stopped",
                &serde_json::json!({}),
                now,
            )
            .await?;
        tracing::info!(session = %id, "session stopped");
    }
    Ok(StatusCode::NO_CONTENT)
}

/// `GET /api/sessions/{id}/export` (GM): the campaign archive as it is now (or as it was left).
pub async fn export_session(
    State(app): State<App>,
    Path(id): Path<SessionId>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let participant = app.participant(id, &headers).await?;
    if participant.role != Role::Gm {
        return Err(ApiError::forbidden());
    }
    let row = app.row(id).await?;
    let out = app
        .tmp_dir()
        .join(format!("export-{id}-{}.zip", uuid::Uuid::now_v7()));
    let result = if row.state == SessionState::Active {
        let session = app.session(id).await?;
        session
            .export(out.clone())
            .await
            .map_err(ApiError::internal)?
    } else {
        // Not running: start it just for the copy, then let it go again.
        let session = SessionHandle::start(id, &PathBuf::from(&row.campaign_path))
            .await
            .map_err(ApiError::internal)?;
        let result = session
            .export(out.clone())
            .await
            .map_err(ApiError::internal)?;
        session.stop(crate::session::SESSION_CLOSED).await;
        result
    };
    result.map_err(ApiError::internal)?;
    let bytes = tokio::fs::read(&out).await.map_err(ApiError::internal);
    tokio::fs::remove_file(&out).await.ok();
    app.db
        .audit(
            Some(id),
            "gm",
            "session_exported",
            &serde_json::json!({}),
            now_ms(),
        )
        .await?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/zip".to_owned()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"session-{id}.zip\""),
            ),
        ],
        Body::from(bytes?),
    )
        .into_response())
}
