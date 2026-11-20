//! Hosting for remote play.

use dnd_net::HttpClient;
use dnd_protocol::{Role, SessionId};
use serde::{Deserialize, Serialize};

use crate::error::IpcError;
use crate::local_server::{LocalServer, now_ms};

use super::secrets::{code_key, gm_key, host_key, token_key};
use super::{RemoteBook, RemoteEntry, RemoteSession, Secrets};

/// What the GM sees after uploading a campaign.
#[derive(Clone, Debug, Serialize, Deserialize, specta::Type)]
pub struct HostedSession {
    pub server: String,
    pub session_id: SessionId,
    pub name: String,
    pub access_code: String,
    pub invite_url: String,
}

/// Uploads the open campaign to `server`. An empty `host_token` uses the one saved for this
/// server; a given one is saved for next time.
pub async fn host(
    local: &LocalServer,
    server: &str,
    host_token: &str,
    secrets: &dyn Secrets,
    book: &RemoteBook,
) -> Result<HostedSession, IpcError> {
    if local.db().remote_binding().await?.is_some() {
        return Err(IpcError::user(
            "campaign_on_server",
            "stop the existing hosted session before hosting this campaign again",
        ));
    }
    let http = HttpClient::new(server)?;
    let base = http.base().to_owned();
    let host_token = match host_token.trim() {
        "" => secrets
            .get(&host_key(&base))
            .ok_or_else(|| IpcError::user("no_host_token", "enter the server's host token"))?,
        given => given.to_owned(),
    };
    let archive =
        std::env::temp_dir().join(format!("dndstudio-upload-{}.zip", uuid::Uuid::now_v7()));
    // Originals stay home: the server serves derived files only.
    let exported = local.export(&archive, false).await;
    let created = match exported {
        Ok(_) => http.create_session(&host_token, &archive).await,
        Err(e) => {
            std::fs::remove_file(&archive).ok();
            return Err(e);
        }
    };
    std::fs::remove_file(&archive).ok();
    let created = created?;
    secrets.set(&host_key(&base), &host_token)?;
    secrets.set(&gm_key(&base, created.session_id), &created.gm_key)?;
    secrets.set(&code_key(&base, created.session_id), &created.access_code)?;
    book.save(RemoteEntry {
        local_campaign: Some(local.folder().display().to_string()),
        server: base.clone(),
        session_id: created.session_id,
        session_name: created.name.clone(),
        hosted: true,
        name: None,
        role: Some(Role::Gm),
        user_id: None,
        invite_url: Some(created.invite_url.clone()),
        access_code: None,
        saved_at_ms: now_ms(),
    })?;
    local
        .db()
        .set_remote_binding(Some(&format!("{base}/{}", created.session_id)))
        .await?;
    tracing::info!(server = %base, session = %created.session_id, "campaign uploaded");
    Ok(HostedSession {
        server: base,
        session_id: created.session_id,
        name: created.name,
        access_code: created.access_code,
        invite_url: created.invite_url,
    })
}

/// Joins with an invite link, an access code and a name (a player), and remembers the token.
pub async fn join(
    invite: &str,
    access_code: &str,
    name: &str,
    secrets: &dyn Secrets,
    book: &RemoteBook,
) -> Result<(RemoteEntry, String), IpcError> {
    let (server, session) = dnd_net::parse_invite(invite)?;
    let http = HttpClient::new(&server)?;
    let joined = http.join_player(session, access_code, name).await?;
    secrets.set(&token_key(&server, session), &joined.token)?;
    let entry = RemoteEntry {
        local_campaign: None,
        server,
        session_id: session,
        session_name: joined.session_name,
        hosted: false,
        name: Some(joined.name),
        role: Some(joined.role),
        user_id: Some(joined.user_id),
        invite_url: Some(invite.trim().to_owned()),
        access_code: None,
        saved_at_ms: now_ms(),
    };
    book.save(entry.clone())?;
    Ok((entry, joined.token))
}

/// The token to connect to a saved session with: the participant token, or — for a hosted
/// session the GM has not joined yet — a fresh one from the GM key.
pub async fn token_for(
    server: &str,
    session: SessionId,
    secrets: &dyn Secrets,
    book: &RemoteBook,
) -> Result<(RemoteEntry, String), IpcError> {
    let mut entry = book
        .find(server, session)
        .ok_or_else(|| IpcError::user("not_found", "unknown session"))?;
    if let Some(token) = secrets.get(&token_key(server, session)) {
        return Ok((entry, token));
    }
    let key = secrets
        .get(&gm_key(server, session))
        .ok_or_else(|| IpcError::user("unauthorized", "no saved access to this session"))?;
    let joined = HttpClient::new(server)?.join_gm(session, &key).await?;
    secrets.set(&token_key(server, session), &joined.token)?;
    entry.name = Some(joined.name);
    entry.role = Some(joined.role);
    entry.user_id = Some(joined.user_id);
    entry.saved_at_ms = now_ms();
    book.save(entry.clone())?;
    Ok((entry, joined.token))
}

/// Saved sessions with the access codes of hosted ones filled in from the keychain.
#[must_use]
pub fn sessions(secrets: &dyn Secrets, book: &RemoteBook) -> Vec<RemoteEntry> {
    book.list()
        .into_iter()
        .map(|e| RemoteEntry {
            access_code: e
                .hosted
                .then(|| secrets.get(&code_key(&e.server, e.session_id)))
                .flatten(),
            ..e
        })
        .collect()
}

/// Forgets a saved session and its secrets.
pub fn forget(
    server: &str,
    session: SessionId,
    secrets: &dyn Secrets,
    book: &RemoteBook,
) -> Result<(), IpcError> {
    for key in [
        gm_key(server, session),
        code_key(server, session),
        token_key(server, session),
    ] {
        secrets.delete(&key);
    }
    book.remove(server, session)
}

impl RemoteSession {
    /// Stops the session on the server (GM).
    pub async fn stop(&self) -> Result<(), IpcError> {
        if self.role != Role::Gm {
            return Err(IpcError::user(
                "forbidden",
                "only the GM may stop the session",
            ));
        }
        self.http.stop(self.entry.session_id, &self.token).await?;
        Ok(())
    }
}
