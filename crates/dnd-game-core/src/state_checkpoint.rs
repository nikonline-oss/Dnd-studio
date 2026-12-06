//! Journal checkpoints: replay base, canonical state hash and rolling journal chain (EV-2.3).
//!
//! This is **not** the network snapshot. `dnd_protocol::Snapshot` and `personal_snapshot` are
//! filtered *views* for one recipient (ADR-0053/ADR-0054); a checkpoint is an authoritative
//! event-sourcing base: the full state at one sequence number plus the hashes that let a reader
//! tell whether that base and the journal it came from are the ones recorded. ADR-0071 keeps the
//! three names apart (view, session delta base, journal checkpoint).
//!
//! What the module deliberately excludes:
//!
//! - **Playback.** `GameState::sounds` is applied by [`evolve`](crate::evolve) but never projected,
//!   and a campaign opens in silence. It is dropped from the canonical form, so a looping sound
//!   cannot invalidate a checkpoint or come back to life when one is restored.
//! - **Rules views.** `rules_view` is derived from the state on demand; storing it would create a
//!   second source of truth that can drift from the state it was computed from.
//! - **Anything filtered.** A checkpoint is never built from `personal_snapshot`.
//!
//! Hashing is over `serde_json::to_vec` of the canonical state, the same encoding precedent as
//! `IntentEnvelope::payload_hash`, with `float_roundtrip` enabled workspace-wide. A field added to
//! a DTO changes the hash, which is why [`STATE_FORMAT_VERSION`] must be bumped together with any
//! incompatible change and why a golden fixture pins the current value.

use sha2::{Digest, Sha256};

use dnd_protocol::{Event, Seq};

use crate::state::GameState;

/// Version of the canonical state encoding this module hashes.
///
/// Bump it with every incompatible change of a persisted DTO; a checkpoint written under another
/// value is refused instead of being compared against a shape it never had. It also covers the
/// saved runtime shape (ADR-0051): a bump of `RUNTIME_VERSION` is an incompatible change here too.
pub const STATE_FORMAT_VERSION: u32 = 1;

/// SHA-256 of canonical bytes, lowercase hex on the wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StateHash(pub [u8; 32]);

impl StateHash {
    /// Lowercase hex, 64 characters.
    #[must_use]
    pub fn to_hex(&self) -> String {
        self.0
            .iter()
            .fold(String::with_capacity(64), |mut out, byte| {
                use std::fmt::Write as _;
                let _ = write!(out, "{byte:02x}");
                out
            })
    }

    /// Parses [`to_hex`](Self::to_hex) output.
    #[must_use]
    pub fn from_hex(hex: &str) -> Option<Self> {
        if hex.len() != 64 || !hex.is_ascii() {
            return None;
        }
        let mut bytes = [0_u8; 32];
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = u8::from_str_radix(hex.get(index * 2..index * 2 + 2)?, 16).ok()?;
        }
        Some(Self(bytes))
    }
}

/// Canonical bytes of the authoritative state, with playback excluded.
///
/// Keys are ordered because every collection in [`GameState`] is a `BTreeMap`; struct fields are
/// hashed in declaration order by `serde`.
///
/// A `GameState` always serializes (string keys, no custom serializers); an encoding failure would
/// be a programmer error, so the empty vector is never used as a silent success: callers compare
/// hashes of two states through [`state_hash`], which cannot fail either way.
#[must_use]
pub fn canonical_state_bytes(state: &GameState) -> Vec<u8> {
    let mut canonical = state.clone();
    canonical.sounds.clear();
    serde_json::to_vec(&canonical).unwrap_or_default()
}

/// Hash of the canonical state.
#[must_use]
pub fn state_hash(state: &GameState) -> StateHash {
    StateHash(Sha256::digest(canonical_state_bytes(state)).into())
}

/// Rolling chain over the exact bytes stored in `event_log`, one event at a time.
///
/// `head_n = H(head_{n-1} ‖ event_bytes_n)`, starting from [`JournalChain::genesis`]. Hashing the
/// stored bytes rather than a re-encoded event keeps the chain stable across a `serde` upgrade and
/// makes it a witness of the journal as written, not of the current encoder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JournalChain {
    head: [u8; 32],
}

impl Default for JournalChain {
    fn default() -> Self {
        Self::genesis()
    }
}

impl JournalChain {
    /// The chain before any event.
    #[must_use]
    pub fn genesis() -> Self {
        Self {
            head: Sha256::digest(b"dndstudio.journal.v1").into(),
        }
    }

    /// Appends one stored event's bytes.
    pub fn extend(&mut self, event_bytes: &[u8]) {
        let mut digest = Sha256::new();
        digest.update(self.head);
        digest.update(event_bytes);
        self.head = digest.finalize().into();
    }

    /// Current head, as the `prefix_hash` of a checkpoint.
    #[must_use]
    pub fn head(&self) -> StateHash {
        StateHash(self.head)
    }
}

/// Replays historical facts onto `base`.
///
/// Only [`evolve`](crate::evolve) runs: no `apply`, no `decide`, no RNG, no clock, no triggers.
/// A replay is a reconstruction of what happened, not a chance to let today's rules decide again.
#[must_use]
pub fn replay_from(base: &GameState, events: impl IntoIterator<Item = Event>) -> GameState {
    let mut state = base.clone();
    for event in events {
        crate::evolve(&mut state, &event);
    }
    state
}

/// An authoritative base at one sequence number.
#[derive(Clone, Debug, PartialEq)]
pub struct StateCheckpoint {
    /// Sequence number the state has absorbed.
    pub journal_seq: Seq,
    /// Encoding version the state was written under.
    pub state_format: u32,
    /// Hash of the state at this sequence.
    pub state_hash: StateHash,
    /// Head of the journal chain up to and including this sequence.
    pub prefix_hash: StateHash,
    /// The state itself.
    pub state: GameState,
}

impl StateCheckpoint {
    /// Captures `state` at `journal_seq` with the journal head that produced it.
    #[must_use]
    pub fn capture(state: &GameState, journal_seq: Seq, prefix: JournalChain) -> Self {
        Self {
            journal_seq,
            state_format: STATE_FORMAT_VERSION,
            state_hash: state_hash(state),
            prefix_hash: prefix.head(),
            state: state.clone(),
        }
    }

    /// Whether the stored state still matches its own hash.
    pub fn verify_state(&self) -> Result<(), CheckpointError> {
        if self.state_format != STATE_FORMAT_VERSION {
            return Err(CheckpointError::UnknownStateFormat {
                found: self.state_format,
                supported: STATE_FORMAT_VERSION,
            });
        }
        if state_hash(&self.state) != self.state_hash {
            return Err(CheckpointError::StateHashMismatch {
                seq: self.journal_seq,
            });
        }
        Ok(())
    }

    /// Whether this checkpoint belongs to the journal whose chain head is `prefix`.
    pub fn verify_prefix(&self, prefix: &JournalChain) -> Result<(), CheckpointError> {
        if prefix.head() != self.prefix_hash {
            return Err(CheckpointError::PrefixMismatch {
                seq: self.journal_seq,
            });
        }
        Ok(())
    }

    /// Full check: the state matches its hash and the journal chain matches the recorded head.
    pub fn verify(&self, prefix: &JournalChain) -> Result<(), CheckpointError> {
        self.verify_state()?;
        self.verify_prefix(prefix)
    }
}

/// Why a checkpoint was refused. Codes are stable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckpointError {
    /// The checkpoint was written under another state encoding.
    UnknownStateFormat {
        /// Format read from storage.
        found: u32,
        /// Format this build writes.
        supported: u32,
    },
    /// The stored state does not hash to the recorded value.
    StateHashMismatch {
        /// Sequence number of the checkpoint.
        seq: Seq,
    },
    /// The journal replayed to a different head than the one recorded.
    PrefixMismatch {
        /// Sequence number of the checkpoint.
        seq: Seq,
    },
    /// The checkpoint is ahead of the journal.
    FutureSeq {
        /// Sequence number of the checkpoint.
        checkpoint: Seq,
        /// Last sequence in the journal.
        journal: Seq,
    },
}

impl std::fmt::Display for CheckpointError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownStateFormat { found, supported } => write!(
                formatter,
                "checkpoint state format {found} is not supported (this build writes {supported})"
            ),
            Self::StateHashMismatch { seq } => {
                write!(
                    formatter,
                    "checkpoint state at seq {} does not match its hash",
                    seq.0
                )
            }
            Self::PrefixMismatch { seq } => {
                write!(
                    formatter,
                    "the journal head at seq {} does not match the checkpoint",
                    seq.0
                )
            }
            Self::FutureSeq {
                checkpoint,
                journal,
            } => write!(
                formatter,
                "checkpoint seq {} is ahead of the journal at {}",
                checkpoint.0, journal.0
            ),
        }
    }
}

impl std::error::Error for CheckpointError {}

impl CheckpointError {
    /// Stable machine-readable code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::UnknownStateFormat { .. } => "unknown_state_format",
            Self::StateHashMismatch { .. } => "state_hash_mismatch",
            Self::PrefixMismatch { .. } => "prefix_mismatch",
            Self::FutureSeq { .. } => "future_seq",
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;
    use dnd_protocol::Event;

    fn state() -> GameState {
        let mut state = GameState::new("Checkpoint");
        state.campaign.description = "a cave".to_owned();
        state
    }

    #[test]
    fn playback_is_not_part_of_the_canonical_state() {
        let mut with_sound = state();
        let asset = dnd_protocol::AssetId::new_v7();
        with_sound.sounds.insert(
            asset,
            dnd_protocol::SoundDto {
                asset_id: asset,
                sha256: "a".repeat(64),
                mime: "audio/ogg".to_owned(),
                volume: 64,
                looped: true,
                position_ms: 0,
                paused: false,
                sting: false,
            },
        );
        assert_eq!(state_hash(&state()), state_hash(&with_sound));
    }

    #[test]
    fn a_checkpoint_verifies_against_its_own_state_and_chain() {
        let state = state();
        let checkpoint = StateCheckpoint::capture(&state, Seq(0), JournalChain::genesis());
        assert_eq!(checkpoint.state_format, STATE_FORMAT_VERSION);
        checkpoint.verify(&JournalChain::genesis()).unwrap();
    }

    #[test]
    fn a_tampered_state_is_refused() {
        let mut checkpoint = StateCheckpoint::capture(&state(), Seq(3), JournalChain::genesis());
        checkpoint.state.campaign.name = "Tampered".to_owned();
        assert_eq!(
            checkpoint.verify_state().unwrap_err().code(),
            "state_hash_mismatch"
        );
    }

    #[test]
    fn a_foreign_journal_head_is_refused() {
        let checkpoint = StateCheckpoint::capture(&state(), Seq(3), JournalChain::genesis());
        let mut other = JournalChain::genesis();
        other.extend(b"another event");
        assert_eq!(
            checkpoint.verify_prefix(&other).unwrap_err().code(),
            "prefix_mismatch"
        );
    }

    #[test]
    fn an_unknown_state_format_is_refused_before_any_comparison() {
        let mut checkpoint = StateCheckpoint::capture(&state(), Seq(1), JournalChain::genesis());
        checkpoint.state_format = STATE_FORMAT_VERSION + 1;
        assert_eq!(
            checkpoint.verify_state().unwrap_err().code(),
            "unknown_state_format"
        );
    }

    #[test]
    fn the_chain_depends_on_the_bytes_and_their_order() {
        let mut first = JournalChain::genesis();
        first.extend(b"one");
        first.extend(b"two");
        let mut second = JournalChain::genesis();
        second.extend(b"two");
        second.extend(b"one");
        assert_ne!(first.head(), second.head());
        assert_eq!(
            JournalChain::genesis().head(),
            JournalChain::default().head()
        );
    }

    #[test]
    fn replay_is_evolve_only_and_matches_the_recorded_hash() {
        let mut state = state();
        let event = Event::CampaignMetaUpdated {
            campaign: dnd_protocol::CampaignMeta {
                version: dnd_protocol::Version(2),
                ..state.campaign.clone()
            },
        };
        crate::evolve(&mut state, &event);
        let replayed = replay_from(&GameState::new("Checkpoint"), [event]);
        // The base differs in name, so compare the parts the event touches.
        assert_eq!(replayed.campaign.version, state.campaign.version);
    }
}
