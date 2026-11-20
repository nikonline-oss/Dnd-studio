//! Offline edits, synchronization and GM conflict resolution.

use super::AppState;
use crate::error::IpcError;
use crate::remote::RemoteStatus;
use dnd_protocol::IntentEnvelope;
use serde::Serialize;
use tauri::State;

#[derive(Clone, Debug, Serialize, specta::Type)]
pub struct PendingEdit {
    pub id: String,
    pub envelope: IntentEnvelope,
    pub conflict: Option<dnd_protocol::RejectReason>,
    pub server_data: Option<String>,
}

#[derive(Clone, Debug, Serialize, specta::Type)]
pub struct PendingEdits {
    pub binding: Option<String>,
    pub edits: Vec<PendingEdit>,
}

#[tauri::command]
#[specta::specta]
pub async fn remote_pending(state: State<'_, AppState>) -> Result<PendingEdits, IpcError> {
    let remote = state.remote.lock().await.clone();
    let snapshot = remote.as_ref().and_then(|r| r.snapshot().ok());
    let guard = state.server.lock().await;
    let Some(local) = guard.as_ref() else {
        return Ok(PendingEdits {
            binding: None,
            edits: Vec::new(),
        });
    };
    let binding = local.db().remote_binding().await?;
    let edits: Vec<PendingEdit> = local
        .db()
        .pending_ops()
        .await?
        .into_iter()
        .map(|op| PendingEdit {
            id: op.envelope.intent_id.to_string(),
            envelope: op.envelope.clone(),
            server_data: if let dnd_protocol::Intent::UpdateJournalEntry { id, .. } =
                &op.envelope.intent
            {
                remote
                    .as_ref()
                    .and_then(|remote| remote.with_state(|state| state.journal.get(id).cloned()))
                    .flatten()
                    .and_then(|entry| serde_json::to_string_pretty(&entry).ok())
            } else {
                snapshot.as_ref().and_then(|snapshot| {
                    let intent = serde_json::to_value(&op.envelope.intent).ok()?;
                    let snapshot = serde_json::to_value(snapshot).ok()?;
                    let target_id = [
                        "id",
                        "character_id",
                        "token_id",
                        "combatant_id",
                        "combat_id",
                        "board_id",
                        "map_id",
                    ]
                    .into_iter()
                    .find_map(|key| intent.get(key).and_then(|v| v.as_str()));
                    let target = match target_id {
                        Some(id) => snapshot
                            .as_object()?
                            .values()
                            .filter_map(|v| v.as_array())
                            .flatten()
                            .find(|entity| entity.get("id").and_then(|v| v.as_str()) == Some(id))?,
                        None if matches!(
                            op.envelope.intent,
                            dnd_protocol::Intent::AdvanceGameTime { .. }
                        ) =>
                        {
                            snapshot.get("campaign")?.get("game_clock")?
                        }
                        None if matches!(
                            op.envelope.intent,
                            dnd_protocol::Intent::UpdateCampaignMeta { .. }
                        ) =>
                        {
                            snapshot.get("campaign")?
                        }
                        None => return None,
                    };
                    serde_json::to_string_pretty(target).ok()
                })
            },
            conflict: op.conflict,
        })
        .collect();
    drop(guard);
    Ok(PendingEdits { binding, edits })
}

#[tauri::command]
#[specta::specta]
pub async fn remote_sync(state: State<'_, AppState>) -> Result<(), IpcError> {
    let remote = state
        .remote
        .lock()
        .await
        .clone()
        .ok_or_else(|| IpcError::user("not_in_remote_session", "no remote session"))?;
    if remote.status() != RemoteStatus::Online {
        return Ok(());
    }
    let mut guard = state.server.lock().await;
    let mut needs_refresh = false;
    if let Some(local) = guard.as_ref() {
        needs_refresh = !local.db().pending_ops().await?.is_empty()
            || local.db().has_speculative_events().await?
            || remote
                .snapshot()
                .is_ok_and(|snapshot| snapshot.seq != local.snapshot().seq);
        remote.sync_pending(local.db()).await?;
    }
    if needs_refresh {
        remote.refresh_replica(&mut guard).await?;
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn remote_resolve(
    state: State<'_, AppState>,
    id: String,
    apply_mine: bool,
) -> Result<(), IpcError> {
    let remote = state
        .remote
        .lock()
        .await
        .clone()
        .ok_or_else(|| IpcError::user("not_in_remote_session", "no remote session"))?;
    if remote.info().role != dnd_protocol::Role::Gm {
        return Err(IpcError::user(
            "forbidden",
            "only the GM resolves offline edits",
        ));
    }
    let guard = state.server.lock().await;
    let local = guard.as_ref().ok_or_else(IpcError::no_campaign)?;
    let op = local
        .db()
        .pending_ops()
        .await?
        .into_iter()
        .find(|op| op.envelope.intent_id.to_string() == id)
        .ok_or_else(|| IpcError::user("not_found", "offline edit not found"))?;
    if apply_mine {
        let Some(dnd_protocol::RejectReason::StaleVersion { current }) = op.conflict else {
            return Err(IpcError::user("invalid", "this edit cannot be rebased"));
        };
        let mut envelope = op.envelope;
        envelope.intent_id = dnd_protocol::IntentId::new_v7();
        envelope.expected_version = Some(current);
        local
            .db()
            .rebase_pending_op(op.id, &envelope, current.0)
            .await?;
    } else {
        local.db().delete_pending_op(op.id).await?;
    }
    Ok(())
}
