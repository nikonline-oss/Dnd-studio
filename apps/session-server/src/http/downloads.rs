//! Download visible media and installed packages with their distinct file rules.

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};

use dnd_protocol::SessionId;

use crate::app::App;
use crate::error::ApiError;

/// Content-addressed files are immutable, while access belongs to this participant.
const IMMUTABLE_CACHE_CONTROL: &str = "private, max-age=31536000, immutable";

/// `GET /api/sessions/{id}/assets/{sha256}`: a served (WebP) file the participant may see.
pub async fn asset(
    State(app): State<App>,
    Path((id, sha256)): Path<(SessionId, String)>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let participant = app.participant(id, &headers).await?;
    let not_found = || ApiError::new(StatusCode::NOT_FOUND, "not_found", "no such asset");
    if !dnd_assets::is_sha256_hex(&sha256) {
        return Err(not_found());
    }
    let session = app.session(id).await?;
    if !session
        .asset_visible(sha256.clone(), participant.role)
        .await
        .map_err(ApiError::internal)?
    {
        return Err(not_found());
    }
    // A picture (`.webp`) or a sound (`.audio`, ADR-0026); the client knows the sound's type.
    let dir = app.session_dir(id).join("assets");
    let (bytes, content_type) = match tokio::fs::read(dir.join(format!("{sha256}.webp"))).await {
        Ok(bytes) => (bytes, "image/webp"),
        Err(_) => (
            tokio::fs::read(dir.join(format!("{sha256}.audio")))
                .await
                .map_err(|_| not_found())?,
            "application/octet-stream",
        ),
    };
    Ok((
        [
            (header::CONTENT_TYPE, content_type),
            // Content-addressed: a hash never changes its bytes.
            (header::CACHE_CONTROL, IMMUTABLE_CACHE_CONTROL),
        ],
        bytes,
    )
        .into_response())
}

/// The package of an installed plugin; all participants may read shared rule compendia.
pub async fn plugin_package(
    State(app): State<App>,
    Path((id, sha256)): Path<(SessionId, String)>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    app.participant(id, &headers).await?;
    let not_found = || {
        ApiError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "no such installed plugin",
        )
    };
    if !dnd_assets::is_sha256_hex(&sha256) {
        return Err(not_found());
    }
    let session = app.session(id).await?;
    if !session
        .plugin_visible(sha256.clone())
        .await
        .map_err(ApiError::internal)?
    {
        return Err(not_found());
    }
    let path = app
        .session_dir(id)
        .join("assets/plugins")
        .join(format!("{sha256}.dndplugin"));
    let max = dnd_plugin::PackageLimits::DEFAULT.max_package_bytes;
    if tokio::fs::metadata(&path)
        .await
        .map_err(|_| not_found())?
        .len()
        > max
    {
        return Err(ApiError::bad_request(
            "too_large",
            "plugin exceeds the package size limit",
        ));
    }
    let bytes = tokio::fs::read(path).await.map_err(|_| not_found())?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/zip"),
            (header::CACHE_CONTROL, IMMUTABLE_CACHE_CONTROL),
        ],
        bytes,
    )
        .into_response())
}
