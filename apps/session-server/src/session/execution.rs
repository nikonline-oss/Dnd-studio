//! Execution for the session task.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use dnd_game_core::{Actor, ForPlayers, filter_for_players, join, may_change_visibility};
use dnd_protocol::{Intent, IntentEnvelope, IntentOutcome, RejectReason, UserDto};

use crate::now_ms;

use super::Broadcast;
use super::audience::request_owners;
use super::replay::refresh_checkpoint;
use super::runtime::SessionTask;

/// Intents whose batches never change visibility (ADR-0022): no copy of the state is kept for
/// them. If one still produced such a batch, players get a fresh snapshot instead.
fn keeps_visibility(intent: &Intent) -> bool {
    matches!(
        intent,
        Intent::MoveToken { .. }
            | Intent::SendMessage { .. }
            | Intent::RollDice { .. }
            | Intent::ApplyFog { .. }
    )
}

impl SessionTask {
    pub(super) async fn submit(
        &mut self,
        envelope: &IntentEnvelope,
        actor: Actor,
    ) -> anyhow::Result<IntentOutcome> {
        let engine = &mut self.engine;
        let events = &self.events;
        let checkpoint = &mut self.checkpoint;
        let assets = &self.assets;
        let last_activity = &self.last_activity;
        last_activity.fetch_max(now_ms(), Ordering::SeqCst);
        if matches!(&envelope.intent, Intent::InstallPlugin { .. }) {
            match engine.recall_intent(envelope, now_ms()).await {
                Ok(Some(outcome)) => {
                    return Ok(outcome);
                }
                Ok(None) => {}
                Err(error) => {
                    return Err(error.into());
                }
            }
        }
        let before = (!keeps_visibility(&envelope.intent)).then(|| engine.state().clone());
        let precondition =
            match super::plugins::plugin_precondition(engine, assets, envelope, actor.role).await {
                Ok(result) => result,
                Err(error) => {
                    return Err(error);
                }
            };
        let result = engine
            .submit_with_precondition(envelope, &actor, now_ms(), precondition)
            .await;
        refresh_checkpoint(engine, checkpoint);
        match result {
            Ok((outcome, Some(batch))) => {
                let players = match &before {
                    Some(before) => filter_for_players(before, engine.state(), &batch),
                    None if !may_change_visibility(&batch) => {
                        filter_for_players(engine.state(), engine.state(), &batch)
                    }
                    None => ForPlayers::Resnapshot,
                };
                let request_owners = request_owners(engine.state(), &batch);
                // No receivers is fine: nobody is connected.
                let _ = events.send(Arc::new(Broadcast {
                    full: batch,
                    players,
                    request_owners,
                }));
                Ok(outcome)
            }
            Ok((outcome, None)) => Ok(outcome),
            Err(e) => Err(e.into()),
        }
    }

    pub(super) async fn join(&mut self, user: UserDto) -> anyhow::Result<Result<(), RejectReason>> {
        let engine = &mut self.engine;
        let events = &self.events;
        let checkpoint = &mut self.checkpoint;
        match join(engine.state(), user.id, &user.name, user.role) {
            Err(reason) => Ok(Err(reason)),
            Ok(joined) if joined.is_empty() => Ok(Ok(())),
            Ok(joined) => match engine.commit_events(joined, Some(user.id), now_ms()).await {
                Ok(batch) => {
                    refresh_checkpoint(engine, checkpoint);
                    let players = filter_for_players(engine.state(), engine.state(), &batch);
                    let _ = events.send(Arc::new(Broadcast {
                        full: batch,
                        players,
                        request_owners: Default::default(),
                    }));
                    Ok(Ok(()))
                }
                Err(e) => Err(e.into()),
            },
        }
    }
}
