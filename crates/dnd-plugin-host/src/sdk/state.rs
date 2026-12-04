//! Rust-owned SDK state and the closed Prelude bridge dispatcher.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::store::{self, CacheHints, Overlay, PluginNamespace, StoreError};

use super::validation::check_hint;
use super::{CacheWrite, JournalRecord, SdkEffects, StoreChange, journal_problem};

/// SDK state for one helper invocation.
///
/// The state lives in Rust and is reachable from the guest only through the prelude's closed
/// bridge function, which the prelude removes from the global object before guest source runs.
#[derive(Debug)]
pub struct SdkState {
    namespace: PluginNamespace,
    overlay: Overlay,
    cache: CacheHints,
    journal: Vec<JournalRecord>,
    cache_writes: Vec<CacheWrite>,
    poisoned: Option<&'static str>,
    now: Instant,
}

impl SdkState {
    /// State over the guest's own namespace and committed rows.
    ///
    /// `now` is read once: cache expiry is derived data, and a single instant per invocation
    /// keeps repeated runs of the same bundle comparable.
    #[must_use]
    pub fn new(
        namespace: PluginNamespace,
        committed: BTreeMap<String, Value>,
        cache_entries: usize,
        cache_ttl: Duration,
    ) -> Self {
        Self {
            overlay: Overlay::new(namespace.clone(), committed),
            cache: CacheHints::new(cache_entries, cache_ttl),
            journal: Vec::new(),
            cache_writes: Vec::new(),
            poisoned: None,
            now: Instant::now(),
            namespace,
        }
    }

    /// The namespace this state reads and stages for.
    #[must_use]
    pub fn namespace(&self) -> &PluginNamespace {
        &self.namespace
    }

    /// The first refused operation's code, if the batch is dead.
    #[must_use]
    pub fn poisoned(&self) -> Option<&'static str> {
        self.poisoned
    }

    /// The staged batch, or an empty batch once the invocation is poisoned.
    #[must_use]
    pub fn effects(&self) -> SdkEffects {
        if self.poisoned.is_some() {
            return SdkEffects::default();
        }
        SdkEffects {
            store_changes: self
                .overlay
                .changes()
                .into_iter()
                .map(|(key, value)| StoreChange { key, value })
                .collect(),
            journal_records: self.journal.clone(),
            cache_writes: self.cache_writes.clone(),
        }
    }

    /// Handles one bridge call from the prelude and returns a JSON envelope.
    ///
    /// The envelope is the whole protocol: `{"ok":true,…}` or `{"ok":false,"code":…}`. Values
    /// cross the boundary as compact JSON text, so the guest cannot hand the host a live object.
    pub fn dispatch(&mut self, operation: &str, first: &str, second: &str) -> String {
        if let Some(code) = self.poisoned {
            return failure(code);
        }
        match self.apply(operation, first, second) {
            Ok(answer) => answer.into_json(),
            Err(code) => {
                self.poisoned = Some(code);
                failure(code)
            }
        }
    }

    fn apply(
        &mut self,
        operation: &str,
        first: &str,
        second: &str,
    ) -> Result<Answer, &'static str> {
        match operation {
            // Only Prelude-local validation codes may enter through this private bridge path.
            // dispatch records the refusal before JS receives an error, including caught errors.
            "sdk.reject" => Err(match first {
                "key_invalid" => "key_invalid",
                "not_json" => "not_json",
                "journal_type_invalid" => "journal_type_invalid",
                _ => "unknown_operation",
            }),
            "store.get" => {
                store::validate_key(first).map_err(StoreError::code)?;
                Ok(match self.overlay.get(first) {
                    Some(value) => Answer::Found(value.clone()),
                    None => Answer::Absent,
                })
            }
            "store.set" => {
                let value = parse(second)?;
                self.overlay.set(first, value).map_err(StoreError::code)?;
                Ok(Answer::Done)
            }
            "store.delete" => {
                self.overlay.delete(first).map_err(StoreError::code)?;
                Ok(Answer::Done)
            }
            "cache.get" => {
                store::validate_key(first).map_err(StoreError::code)?;
                Ok(match self.cache.get(first, self.now) {
                    Some(value) => Answer::Found(value),
                    None => Answer::Absent,
                })
            }
            "cache.set" => {
                store::validate_key(first).map_err(StoreError::code)?;
                let value = parse(second)?;
                check_hint(&value).map_err(StoreError::code)?;
                self.cache.set(first, value.clone(), self.now);
                self.cache_writes.push(CacheWrite {
                    key: first.to_owned(),
                    value,
                });
                Ok(Answer::Done)
            }
            "journal.record" => {
                let payload = parse(second)?;
                if let Some(problem) = journal_problem(first, &payload) {
                    return Err(problem.code());
                }
                self.journal.push(JournalRecord {
                    namespace: self.namespace.content_sha256.clone(),
                    kind: first.to_owned(),
                    payload,
                });
                Ok(Answer::Done)
            }
            // Deterministic randomness with an audit record is EV-1.4. A local generator would
            // produce a number this host could not replay, so v0 refuses instead of faking it.
            "dice.roll" | "rng.next" => Err("rng_unavailable"),
            _ => Err("unknown_operation"),
        }
    }
}

/// What one bridge call produced.
enum Answer {
    Found(Value),
    Absent,
    Done,
}

impl Answer {
    fn into_json(self) -> String {
        let envelope = match self {
            Self::Found(value) => json!({ "ok": true, "found": true, "value": value }),
            Self::Absent => json!({ "ok": true, "found": false }),
            Self::Done => json!({ "ok": true }),
        };
        envelope.to_string()
    }
}

fn failure(code: &str) -> String {
    json!({ "ok": false, "code": code }).to_string()
}

fn parse(text: &str) -> Result<Value, &'static str> {
    serde_json::from_str(text).map_err(|_| "not_json")
}
