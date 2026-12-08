//! Versioned golden corpus (EV-7.1).
//!
//! A fixture is a JSONL file: one header line, zero or more event lines, one expectation line.
//! Replaying the events from an empty state must produce exactly the stored hash.
//!
//! The rule that matters: **the runner never derives the expectation it checks**. The expected
//! hash is a literal recorded once (by `--record`, under review) and compared here. If the
//! canonical state form ever changes, the fixtures must be re-recorded and their `hash_version`
//! bumped — the runner refuses a version it does not know instead of silently re-deriving.
//!
//! Nothing here reads the clock, the network or a UI, and randomness is the fixture's own seed.
//! Both the local app and the session server replay this same `evolve` path, so one corpus
//! covers both.

use dnd_game_core::{GameState, evolve_all, state_hash};
use dnd_protocol::Event;
use serde::{Deserialize, Serialize};

/// Canonical state form this build understands.
pub const HASH_VERSION: u32 = 1;

/// Fixture format this build understands.
pub const FIXTURE_FORMAT: u32 = 1;

/// Why a fixture was refused or a replay disagreed.
#[derive(Debug, thiserror::Error)]
pub enum CorpusError {
    /// A line is not valid JSON or does not match its shape.
    #[error("line {line}: {reason}")]
    Malformed { line: usize, reason: String },
    /// The fixture is empty or has no expectation.
    #[error("the fixture has no {0} line")]
    Incomplete(&'static str),
    /// The fixture declares a format or hash version this build does not implement.
    #[error("unsupported {kind} version {found}; this build understands {expected}")]
    UnsupportedVersion {
        kind: &'static str,
        found: u32,
        expected: u32,
    },
    /// The replay produced a different hash than the fixture records.
    #[error("the replay diverged: fixture {expected}, replay {actual}")]
    Diverged { expected: String, actual: String },
    /// The fixture's own header and expectation disagree about how many sequence numbers exist.
    #[error("the fixture counts {declared} events, the journal holds {actual}")]
    CountMismatch { declared: usize, actual: usize },
}

/// First line of a fixture: identities and versions the replay is pinned to.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Header {
    /// Fixture format version.
    pub format: u32,
    /// Canonical state form the expectation was recorded against.
    pub hash_version: u32,
    /// Wire protocol version the events were written with.
    pub protocol_version: u32,
    /// SDK/API version the fixture's plugin facts assume, if any.
    #[serde(default)]
    pub api_version: Option<u32>,
    /// Object schema version of the touched patches, if any.
    #[serde(default)]
    pub object_schema_version: Option<u32>,
    /// Package the fixture's facts belong to, if any.
    #[serde(default)]
    pub plugin: Option<PluginRef>,
    /// Short human description, shown in reports.
    #[serde(default)]
    pub description: String,
}

/// A package identity a fixture is tied to.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PluginRef {
    /// Package id.
    pub id: String,
    /// Package semver.
    pub version: String,
    /// Lowercase hex SHA-256 of the package archive.
    pub archive_sha256: String,
}

/// Last line: what the replay must produce.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Expectation {
    /// Canonical state hash, lowercase hex.
    pub final_state_hash: String,
    /// Number of events replayed; guards against a silently truncated file.
    pub events: usize,
    /// Campaign name the replay starts from, so an empty fixture is still deterministic.
    #[serde(default)]
    pub campaign: Option<String>,
}

/// One parsed fixture.
#[derive(Clone, Debug)]
pub struct Fixture {
    /// Pinned identities and versions.
    pub header: Header,
    /// Events in journal order.
    pub events: Vec<Event>,
    /// The stored expectation.
    pub expected: Expectation,
}

/// What a successful replay produced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replayed {
    /// Canonical hash of the final state.
    pub final_state_hash: String,
    /// Number of events applied.
    pub events: usize,
}

/// Parses a fixture, refusing unknown shapes and versions this build does not implement.
pub fn parse(text: &str) -> Result<Fixture, CorpusError> {
    let mut lines = text.lines().enumerate().filter_map(|(index, line)| {
        let line = line.trim();
        (!line.is_empty()).then_some((index + 1, line))
    });

    let (_, first) = lines.next().ok_or(CorpusError::Incomplete("header"))?;
    let header: Header = serde_json::from_str(first).map_err(|error| CorpusError::Malformed {
        line: 1,
        reason: error.to_string(),
    })?;
    if header.format != FIXTURE_FORMAT {
        return Err(CorpusError::UnsupportedVersion {
            kind: "fixture format",
            found: header.format,
            expected: FIXTURE_FORMAT,
        });
    }
    if header.hash_version != HASH_VERSION {
        return Err(CorpusError::UnsupportedVersion {
            kind: "hash",
            found: header.hash_version,
            expected: HASH_VERSION,
        });
    }

    let mut events = Vec::new();
    let mut expected: Option<Expectation> = None;
    for (line, text) in lines {
        if let Some(expectation) = expected {
            return Err(CorpusError::Malformed {
                line,
                reason: format!(
                    "unexpected content after the expectation ({} events were replayed)",
                    expectation.events
                ),
            });
        }
        // The last line is the expectation; it is the only one without a `kind`.
        let value: serde_json::Value =
            serde_json::from_str(text).map_err(|error| CorpusError::Malformed {
                line,
                reason: error.to_string(),
            })?;
        if value.get("kind").is_some() {
            let event: Event =
                serde_json::from_value(value).map_err(|error| CorpusError::Malformed {
                    line,
                    reason: error.to_string(),
                })?;
            events.push(event);
        } else {
            let expectation: Expectation =
                serde_json::from_value(value).map_err(|error| CorpusError::Malformed {
                    line,
                    reason: error.to_string(),
                })?;
            expected = Some(expectation);
        }
    }

    let expected = expected.ok_or(CorpusError::Incomplete("expectation"))?;
    if expected.events != events.len() {
        return Err(CorpusError::CountMismatch {
            declared: expected.events,
            actual: events.len(),
        });
    }
    Ok(Fixture {
        header,
        events,
        expected,
    })
}

/// Replays a fixture from an empty campaign and compares the result with the stored hash.
pub fn run(fixture: &Fixture) -> Result<Replayed, CorpusError> {
    let mut state = GameState::new(
        fixture
            .expected
            .campaign
            .clone()
            .unwrap_or_else(|| "corpus".to_owned()),
    );
    evolve_all(&mut state, &fixture.events);
    let replayed = Replayed {
        final_state_hash: state_hash(&state).to_hex(),
        events: fixture.events.len(),
    };
    if replayed.final_state_hash != fixture.expected.final_state_hash {
        return Err(CorpusError::Diverged {
            expected: fixture.expected.final_state_hash.clone(),
            actual: replayed.final_state_hash,
        });
    }
    Ok(replayed)
}

/// Builds the expectation for `text`'s events, for `--record`.
///
/// Recording is a separate, explicit act: it writes what the current build produces so a human
/// can review the diff. `run` never calls this.
pub fn record(text: &str) -> Result<(Fixture, String), CorpusError> {
    let mut fixture = parse(text)?;
    let mut state = GameState::new(
        fixture
            .expected
            .campaign
            .clone()
            .unwrap_or_else(|| "corpus".to_owned()),
    );
    evolve_all(&mut state, &fixture.events);
    fixture.expected.final_state_hash = state_hash(&state).to_hex();
    let line =
        serde_json::to_string(&fixture.expected).map_err(|error| CorpusError::Malformed {
            line: 0,
            reason: error.to_string(),
        })?;
    Ok((fixture, line))
}
