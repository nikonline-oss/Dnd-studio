//! Receive, validate and start a campaign upload; return hosting credentials.

use axum::Json;
use axum::extract::{Multipart, State};
use axum::http::{HeaderMap, StatusCode, header};

use dnd_db::{ArchiveLimits, SessionRow, SessionState, read_archive};
use dnd_protocol::SessionId;
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;

use crate::app::{App, bearer};
use crate::error::ApiError;
use crate::now_ms;
use crate::secrets::{hash_secret, new_access_code, new_token, normalize_code, same_secret};
use crate::session::SessionHandle;

/// Answer to `POST /api/sessions`. The secrets are shown once; the server keeps only hashes.
#[derive(Debug, Serialize, Deserialize)]
pub struct CreatedSession {
    pub session_id: SessionId,
    pub name: String,
    pub gm_key: String,
    pub access_code: String,
    pub invite_url: String,
}

/// `POST /api/sessions` with the host token and a multipart field `archive` (a campaign archive).
pub async fn create_session(
    State(app): State<App>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<CreatedSession>), ApiError> {
    let token = bearer(&headers).ok_or_else(ApiError::unauthorized)?;
    if !same_secret(token, &app.config.host_token) {
        tracing::warn!("session creation with a wrong host token");
        return Err(ApiError::unauthorized());
    }
    let active = app.db.count_sessions_in(SessionState::Active).await?;
    if usize::try_from(active).unwrap_or(usize::MAX) >= app.config.limits.max_sessions {
        return Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "too_many_sessions",
            "the server runs as many sessions as it may",
        ));
    }

    let id = SessionId::new_v7();
    let upload = app.tmp_dir().join(format!("upload-{id}.zip"));
    let received = receive_archive(&mut multipart, &upload).await;
    let created = match received {
        Ok(()) => unpack_and_start(&app, id, &upload).await,
        Err(e) => Err(e),
    };
    tokio::fs::remove_file(&upload).await.ok();
    let (handle, row) = match created {
        Ok(created) => created,
        Err(e) => {
            if app.session_dir(id).exists() {
                std::fs::remove_dir_all(app.session_dir(id)).ok();
            }
            return Err(e);
        }
    };

    let gm_key = new_token();
    let access_code = new_access_code();
    let (gm_hash, code_hash) = {
        let (gm_key, code) = (gm_key.clone(), normalize_code(&access_code));
        tokio::task::spawn_blocking(move || -> anyhow::Result<(String, String)> {
            Ok((hash_secret(&gm_key)?, hash_secret(&code)?))
        })
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::internal)?
    };
    let row = SessionRow {
        gm_key_hash: gm_hash,
        access_code_hash: code_hash,
        ..row
    };
    app.db.insert_session(&row).await?;
    app.db
        .audit(
            Some(id),
            "host",
            "session_created",
            &serde_json::json!({ "name": row.name }),
            now_ms(),
        )
        .await?;
    app.insert(handle).await;
    tracing::info!(session = %id, name = %row.name, "session created");

    let base = app
        .config
        .public_url
        .clone()
        .unwrap_or_else(|| request_base(&headers));
    Ok((
        StatusCode::CREATED,
        Json(CreatedSession {
            session_id: id,
            name: row.name,
            gm_key,
            access_code,
            invite_url: format!("{base}/api/sessions/{id}"),
        }),
    ))
}

async fn receive_archive(multipart: &mut Multipart, to: &std::path::Path) -> Result<(), ApiError> {
    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::bad_request("invalid_upload", e.to_string()))?
    {
        if field.name() != Some("archive") {
            continue;
        }
        let mut file = tokio::fs::File::create(to)
            .await
            .map_err(ApiError::internal)?;
        while let Some(chunk) = field
            .chunk()
            .await
            .map_err(|e| ApiError::bad_request("invalid_upload", e.to_string()))?
        {
            file.write_all(&chunk).await.map_err(ApiError::internal)?;
        }
        file.flush().await.map_err(ApiError::internal)?;
        return Ok(());
    }
    Err(ApiError::bad_request(
        "invalid_upload",
        "expected a multipart field `archive`",
    ))
}

/// Unpacks the upload into the session folder and starts the session (which opens, checks and
/// migrates the campaign file).
async fn unpack_and_start(
    app: &App,
    id: SessionId,
    upload: &std::path::Path,
) -> Result<(SessionHandle, SessionRow), ApiError> {
    let dir = app.session_dir(id);
    let limits = ArchiveLimits {
        max_total_bytes: u64::try_from(app.config.limits.max_upload_bytes)
            .unwrap_or(u64::MAX)
            .saturating_mul(4),
        ..ArchiveLimits::DEFAULT
    };
    let (archive, target) = (upload.to_owned(), dir.clone());
    tokio::task::spawn_blocking(move || read_archive(&archive, &target, limits))
        .await
        .map_err(ApiError::internal)??;
    let campaign = dir.join(dnd_db::ARCHIVE_DB);
    let handle = SessionHandle::start(id, &campaign).await.map_err(|e| {
        match e.downcast::<dnd_db::DbError>() {
            Ok(db) => ApiError::from(db),
            Err(other) => ApiError::bad_request("invalid_archive", other.to_string()),
        }
    })?;
    let now = now_ms();
    let row = SessionRow {
        id,
        name: handle.name.clone(),
        state: SessionState::Active,
        gm_key_hash: String::new(),
        access_code_hash: String::new(),
        created_at: now,
        last_activity: now,
        storage_dir: dir.display().to_string(),
        campaign_path: campaign.display().to_string(),
    };
    Ok((handle, row))
}

/// `scheme://host` of the request, for invite links when `DND_PUBLIC_URL` is not set.
fn request_base(headers: &HeaderMap) -> String {
    let host = headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("localhost");
    let scheme = headers
        .get("x-forwarded-proto")
        .and_then(|h| h.to_str().ok())
        .unwrap_or("http");
    format!("{scheme}://{host}")
}
