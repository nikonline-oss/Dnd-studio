//! Join a session as GM or player and issue the participant token.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;

use dnd_db::{ParticipantRow, ParticipantStatus, SessionState};
use dnd_protocol::{RejectReason, Role, SessionId, UserDto, UserId};
use serde::{Deserialize, Serialize};

use crate::app::App;
use crate::error::ApiError;
use crate::now_ms;
use crate::secrets::{new_token, normalize_code, token_hash, verify_secret};

/// `POST /api/sessions/{id}/join`: the GM key, or an access code and a name.
#[derive(Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum JoinRequest {
    Gm { gm_key: String },
    Player { access_code: String, name: String },
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Joined {
    pub session_id: SessionId,
    pub participant_id: uuid::Uuid,
    /// Sent as `Authorization: Bearer` to the WS and the assets; shown once.
    pub token: String,
    pub user_id: UserId,
    pub role: Role,
    pub name: String,
    pub session_name: String,
}

pub async fn join_session(
    State(app): State<App>,
    Path(id): Path<SessionId>,
    Json(request): Json<JoinRequest>,
) -> Result<Json<Joined>, ApiError> {
    let row = app.row(id).await?;
    if row.state != SessionState::Active {
        return Err(ApiError::new(
            StatusCode::GONE,
            "session_closed",
            "the session is no longer running",
        ));
    }
    let (secret, phc, is_gm) = match &request {
        JoinRequest::Gm { gm_key } => (gm_key.clone(), row.gm_key_hash.clone(), true),
        JoinRequest::Player { access_code, .. } => (
            normalize_code(access_code),
            row.access_code_hash.clone(),
            false,
        ),
    };
    let valid = tokio::task::spawn_blocking(move || verify_secret(&secret, &phc))
        .await
        .map_err(ApiError::internal)?;
    if !valid {
        tracing::warn!(session = %id, gm = is_gm, "join with a wrong secret");
        return Err(ApiError::unauthorized());
    }
    let joined = app.db.count_participants(id).await?;
    if usize::try_from(joined).unwrap_or(usize::MAX) >= app.config.limits.max_participants {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "session_full",
            "the session has as many participants as it may",
        ));
    }

    let session = app.session(id).await?;
    let user = match request {
        JoinRequest::Gm { .. } => session.gm.clone(),
        JoinRequest::Player { name, .. } => UserDto {
            id: UserId::new_v7(),
            name,
            role: Role::Player,
        },
    };
    match session.join(user.clone()).await {
        Ok(Ok(Ok(()))) => {}
        Ok(Ok(Err(RejectReason::Invalid { .. }))) => {
            return Err(ApiError::bad_request("invalid_name", "enter a name"));
        }
        Ok(Ok(Err(reason))) => {
            return Err(ApiError::bad_request("invalid", reason.code()));
        }
        Ok(Err(e)) => return Err(ApiError::internal(e)),
        Err(e) => return Err(ApiError::internal(e)),
    }

    let token = new_token();
    let participant = ParticipantRow {
        id: uuid::Uuid::now_v7(),
        session_id: id,
        role: user.role,
        name: user.name.trim().to_owned(),
        user_id: user.id,
        status: ParticipantStatus::Disconnected,
    };
    let now = now_ms();
    app.db
        .insert_participant(&participant, &token_hash(&token), now)
        .await?;
    if is_gm {
        app.db
            .audit(Some(id), "gm", "gm_joined", &serde_json::json!({}), now)
            .await?;
    }
    tracing::info!(session = %id, role = ?participant.role, "participant joined");
    Ok(Json(Joined {
        session_id: id,
        participant_id: participant.id,
        token,
        user_id: participant.user_id,
        role: participant.role,
        name: participant.name,
        session_name: row.name,
    }))
}
