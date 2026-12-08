//! One plugin run, end to end: recall, authority, pinned package, guest process, effect
//! validation and the authoritative commit (EV-1.1–1.3).
//!
//! This crate is the only place where a guest process, the campaign database and the effects
//! bridge meet. Keeping it separate is the point:
//!
//! - `dnd-plugin-host` owns the process boundary and knows nothing about campaigns;
//! - `dnd-plugin-adapter` maps reported effects to protocol facts and knows nothing about I/O;
//! - `dnd-db` owns the authoritative transaction and knows nothing about guests.
//!
//! The order below is the contract, not an implementation detail:
//!
//! 1. authority — only GM roles may run a plugin;
//! 2. recall — a repeat of an accepted intent returns the stored outcome and never reaches the
//!    package or the guest;
//! 3. package identity — the installed archive hash must equal the one the intent pinned;
//! 4. guest execution in a disposable helper process, given only a personal view;
//! 5. effect validation by the adapter, against the committed store rows;
//! 6. one authoritative commit that also records the intent receipt, before anyone is told.
//!
//! Not in this slice: the Tauri command and the session-server branch that call [`Runner`]
//! (EV-1.3d), and cache application — `ctx.cache` stays derived and is deliberately not written
//! here.

mod entropy;
mod error;

pub use error::RunError;

use std::sync::Arc;

use dnd_db::{CampaignDb, CampaignEngine, EngineError};
use dnd_game_core::{Actor, Viewer, personal_snapshot};
use dnd_plugin_adapter::{EffectLimits, prepare_effects};
use dnd_plugin_host::{
    AllowedSource, CancelHandle, GuestOutcome, Host, HostOutcome, InvokeRequest, SdkInput,
    store::PluginNamespace,
};
use dnd_protocol::{Event, EventBatch, Intent, IntentEnvelope, IntentOutcome, RejectReason};

/// Outcome of one invocation attempt.
#[derive(Debug)]
pub struct RunOutcome {
    /// What the caller reports to the client.
    pub outcome: IntentOutcome,
    /// The committed batch, `None` when the intent was a repeat or a rejection wrote nothing.
    pub batch: Option<EventBatch>,
}

impl RunOutcome {
    fn rejected(reason: RejectReason) -> Self {
        Self {
            outcome: IntentOutcome::Rejected { reason },
            batch: None,
        }
    }
}

/// Runs plugin entrypoints for one campaign.
#[derive(Debug, Clone)]
pub struct Runner {
    host: Arc<Host>,
    campaign: String,
    limits: EffectLimits,
}

impl Runner {
    /// Builds a runner for `campaign`. `limits` bounds the effects one run may report.
    #[must_use]
    pub fn new(host: Arc<Host>, campaign: impl Into<String>, limits: EffectLimits) -> Self {
        Self {
            host,
            campaign: campaign.into(),
            limits,
        }
    }

    /// Runs one invocation and commits its facts, or refuses without touching the guest.
    ///
    /// `source` is the allowlisted bundle to execute. Today only internal fixtures exist
    /// (`ExecutionTrust::InternalFixtures`), so a user package cannot be expressed here until the
    /// package wiring and OS rights land; this function cannot widen that.
    pub async fn invoke(
        &self,
        engine: &mut CampaignEngine,
        envelope: &IntentEnvelope,
        actor: &Actor,
        now_ms: i64,
        source: &AllowedSource,
    ) -> Result<RunOutcome, RunError> {
        let Intent::InvokePluginEntrypoint {
            plugin_id,
            input,
            expected_archive_sha256,
            ..
        } = &envelope.intent
        else {
            return Err(RunError::NotAnInvocation);
        };

        // Authority first: a player must not even learn whether a stored outcome exists.
        if !actor.role.is_game_master() {
            return Ok(RunOutcome::rejected(RejectReason::Forbidden));
        }

        // Recall before any package or guest I/O: an accepted repeat returns the stored outcome.
        if let Some(outcome) = engine.recall_intent(envelope, now_ms).await? {
            return Ok(RunOutcome {
                outcome,
                batch: None,
            });
        }

        // The package must be installed and its content must match what the intent pinned. A
        // mismatch is a refusal, never a silent swap to whatever is installed now.
        let Some(plugin) = engine.state().plugins.get(plugin_id.as_str()) else {
            return Ok(RunOutcome::rejected(RejectReason::NotFound));
        };
        let archive_sha256 = plugin.archive_sha256.clone();
        if archive_sha256 != *expected_archive_sha256 {
            return Ok(RunOutcome::rejected(RejectReason::invalid(
                "expected_archive_sha256",
            )));
        }

        // The guest sees only what this actor may see (ADR-0049), never the full campaign state.
        let viewer = Viewer::of(actor.role, Some(actor.user_id));
        let snapshot = personal_snapshot(
            engine.state(),
            viewer,
            engine.last_seq(),
            engine.recent_chat(),
        );
        let view = serde_json::to_string(&snapshot).map_err(|_| RunError::ViewUnavailable)?;
        let committed = engine
            .state()
            .plugin_store
            .get(&archive_sha256)
            .cloned()
            .unwrap_or_default();

        // Stable campaign entropy (ADR-0050, EV-1.4b): the seed is scoped to this campaign
        // database, read before any OS call, and never rotated after a failed guest or commit.
        let seed = acquire_seed(engine.db(), |buf| getrandom::fill(buf).map_err(|_| ())).await?;
        let context = entropy::context(
            &envelope.intent_id.to_string(),
            &envelope.payload_hash().0,
            source.sha256(),
        );
        let derived = entropy::derive(&seed, &context);
        let outcome = self
            .run_guest(
                source,
                input,
                &view,
                &committed,
                derived.attempt(),
                derived.pad(),
            )
            .await?;
        if outcome.outcome != GuestOutcome::Ok {
            return Err(RunError::Guest {
                outcome: outcome.outcome,
                detail: outcome.detail.unwrap_or_default(),
            });
        }

        // The store namespace is the package content hash (ADR-0066), which is also the pin.
        let namespace = PluginNamespace::new(&archive_sha256, 1)
            .map_err(|_| RunError::Prepare(dnd_plugin_adapter::PrepareError::NamespaceInvalid))?;
        let prepared = prepare_effects(outcome.effects, &namespace, &committed, self.limits)?;
        // `ctx.cache` is derived data: a write here would be lost on restart by design, so this
        // slice does not persist it. The adapter still validates the shape before dropping it.
        let _ = prepared.cache_writes;

        let batch = engine
            .commit_plugin_run(envelope, prepared.events, Some(actor.user_id), now_ms)
            .await?;
        Ok(RunOutcome {
            outcome: IntentOutcome::Accepted {
                seq: batch.last_seq(),
            },
            batch: Some(batch),
        })
    }

    /// Runs the guest on a blocking thread: the helper is a process and must not stall the
    /// async runtime. Everything the closure needs is owned, so no borrow crosses the boundary.
    async fn run_guest(
        &self,
        source: &AllowedSource,
        input: &str,
        view: &str,
        committed: &dnd_protocol::plugin_store::PluginStoreRows,
        attempt: u64,
        pad: &[u8; 256],
    ) -> Result<HostOutcome, RunError> {
        let host = Arc::clone(&self.host);
        let campaign = self.campaign.clone();
        let source = source.clone();
        let input_owned = input.to_owned();
        let view_owned = view.to_owned();
        let committed = committed.clone();
        let pad = pad.to_vec();
        tokio::task::spawn_blocking(move || {
            host.invoke(InvokeRequest {
                campaign: &campaign,
                attempt,
                source: &source,
                input: &input_owned,
                sdk: SdkInput {
                    view: Some(&view_owned),
                    store: Some(&committed),
                    // The guest rolls from host entropy; every draw is recorded in the same
                    // authoritative batch as the other facts (ADR-0079).
                    dice_pad: Some(&pad),
                },
                cancel: CancelHandle::new(),
            })
        })
        .await
        .map_err(|_| RunError::Join)?
        .map_err(RunError::Host)
    }
}

/// Reads the campaign seed, initializing it once from a fallible OS source.
///
/// The seed lives in the campaign metadata and is read before any OS call, so a configured seed
/// is authoritative and never replaced by fresh randomness. Only a campaign without a seed draws
/// a candidate and lets the database pick the winner of a race. The fill closure is a parameter so
/// the failure path is provable without exposing a weak entropy injector to callers.
pub(crate) async fn acquire_seed<F, E>(db: &CampaignDb, mut fill: F) -> Result<[u8; 32], RunError>
where
    F: FnMut(&mut [u8; 32]) -> Result<(), E>,
{
    if let Some(seed) = db.plugin_entropy_seed().await.map_err(EngineError::Db)? {
        return Ok(seed);
    }
    let mut candidate = [0u8; 32];
    fill(&mut candidate).map_err(|_| RunError::EntropyUnavailable)?;
    let seed = db
        .init_plugin_entropy_seed(candidate)
        .await
        .map_err(EngineError::Db)?;
    Ok(seed)
}

/// The facts a guest may produce, for callers that need the type without the runner.
pub type RunEvents = Vec<Event>;
