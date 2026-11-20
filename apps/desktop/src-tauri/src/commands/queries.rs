//! Read commands retain their distinct local, remote and offline authority rules.

use super::AppState;
use crate::error::IpcError;
use crate::local_server::{CampaignInfo, LocalServer};
use crate::remote::RemoteStatus;
use dnd_protocol::{ChatMessageDto, ChatMessageId, JournalEntryDto, JournalEntryId, Snapshot};
use tauri::State;

#[tauri::command]
#[specta::specta]
pub async fn campaign_current(
    state: State<'_, AppState>,
) -> Result<Option<CampaignInfo>, IpcError> {
    if let Some(remote) = state.remote.lock().await.as_ref() {
        return Ok(Some(remote.campaign_info()));
    }
    Ok(state.server.lock().await.as_ref().map(LocalServer::info))
}

#[tauri::command]
#[specta::specta]
pub async fn roll_statistics(
    state: State<'_, AppState>,
) -> Result<Vec<dnd_protocol::RollStatisticsDto>, IpcError> {
    let remote = state.remote.lock().await.clone();
    if let Some(remote) = remote {
        return remote.roll_statistics().await;
    }
    let guard = state.server.lock().await;
    guard
        .as_ref()
        .ok_or_else(IpcError::no_campaign)?
        .roll_statistics()
        .await
}

/// Older chat messages (oldest first) before `before`, at most `limit` (capped at 200).
#[tauri::command]
#[specta::specta]
pub async fn chat_history(
    state: State<'_, AppState>,
    before: Option<ChatMessageId>,
    limit: u32,
) -> Result<Vec<ChatMessageDto>, IpcError> {
    let remote = state.remote.lock().await.clone();
    if let Some(remote) = remote {
        return remote.chat_history(before, limit).await;
    }
    let guard = state.server.lock().await;
    let server = guard.as_ref().ok_or_else(IpcError::no_campaign)?;
    server
        .chat_history(before, usize::try_from(limit).unwrap_or(usize::MAX))
        .await
}

/// Text of one journal entry, filtered for the recipient by the authority;
/// locally the GM sees everything.
#[tauri::command]
#[specta::specta]
pub async fn journal_entry(
    state: State<'_, AppState>,
    id: JournalEntryId,
) -> Result<JournalEntryDto, IpcError> {
    let remote = state.remote.lock().await.clone();
    if let Some(remote) = remote {
        if remote.info().hosted
            && matches!(remote.status(), RemoteStatus::Reconnecting { .. })
            && let Some(local) = state.server.lock().await.as_ref()
        {
            return local
                .journal_entry(&id)
                .ok_or_else(|| IpcError::user("not_found", "journal entry not found"));
        }
        return remote.journal_entry(id).await;
    }
    let guard = state.server.lock().await;
    let server = guard.as_ref().ok_or_else(IpcError::no_campaign)?;
    server
        .journal_entry(&id)
        .ok_or_else(|| IpcError::user("not_found", "journal entry not found"))
}

#[tauri::command]
#[specta::specta]
pub async fn get_snapshot(state: State<'_, AppState>) -> Result<Snapshot, IpcError> {
    if let Some(remote) = state.remote.lock().await.as_ref() {
        if remote.info().hosted
            && matches!(remote.status(), RemoteStatus::Reconnecting { .. })
            && let Some(local) = state.server.lock().await.as_ref()
        {
            return Ok(local.snapshot());
        }
        return remote.snapshot();
    }
    state
        .server
        .lock()
        .await
        .as_ref()
        .map(LocalServer::snapshot)
        .ok_or_else(IpcError::no_campaign)
}

/// What a sheet shows besides its data (computed fields, resources) under the campaign's system;
/// `None` without one. Evaluated by the core's rules, locally or on the session's state.
#[tauri::command]
#[specta::specta]
pub async fn sheet_view(
    state: State<'_, AppState>,
    sheet_json: String,
    character_id: Option<dnd_protocol::CharacterId>,
) -> Result<Option<crate::plugins::SheetView>, IpcError> {
    if let Some(remote) = state.remote.lock().await.as_ref() {
        if remote.info().hosted
            && matches!(remote.status(), RemoteStatus::Reconnecting { .. })
            && let Some(local) = state.server.lock().await.as_ref()
        {
            // The local replica is the campaign's own file: authoritative for this machine.
            return Ok(crate::plugins::sheet_view_for_character(
                local.state(),
                &sheet_json,
                character_id,
                crate::plugins::SheetAuthority::Full,
            ));
        }
        // A remote view is filtered by role and person (ADR-0049); it must not be used to derive
        // values the authority would compute from hidden data (ADR-0054).
        let authority = remote.sheet_authority(character_id);
        return Ok(remote
            .with_state(|s| {
                crate::plugins::sheet_view_for_character(s, &sheet_json, character_id, authority)
            })
            .flatten());
    }
    let guard = state.server.lock().await;
    let server = guard.as_ref().ok_or_else(IpcError::no_campaign)?;
    Ok(crate::plugins::sheet_view_for_character(
        server.state(),
        &sheet_json,
        character_id,
        crate::plugins::SheetAuthority::Full,
    ))
}
