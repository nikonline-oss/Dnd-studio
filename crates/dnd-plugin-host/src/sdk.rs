//! Prelude SDK v0: what a guest may call, and what the host accepts back (ADR-0067, EV-1.2).
//!
//! The SDK is one-frame: the guest receives an immutable `view` snapshot, reads committed
//! `store` rows of its own namespace and stages effects in memory. Nothing is committed here.
//! The helper validates every operation as it happens, and the host validates the reported batch
//! again with the same functions, so a bug in either side cannot turn a refusal into a write.
//!
//! Two properties this module makes mechanical rather than promised:
//!
//! - **All or nothing.** The first refused SDK operation poisons the invocation: the state keeps
//!   the first stable code, every later operation is refused, and [`SdkState::effects`] returns
//!   an empty batch. A guest that catches the JavaScript error cannot rescue the batch.
//! - **A record is not an event.** [`JournalRecord`] carries the namespace the host stamped from
//!   the invocation, the guest's local label and an opaque payload. There is no field a guest can
//!   use to claim a sequence number, an actor or a core event type; turning a record into an
//!   authoritative event belongs to the commit slice (EV-1.3).
//!
//! Deliberately absent from v0: randomness and dice (`rng_unavailable` until EV-1.4), system
//! rules such as HP/AC/`applyDamage` (a system plugin facade over this SDK, ADR-0005), audience
//! filtering (the caller supplies an already-filtered `view`; this crate cannot prove
//! noninterference) and any commit path.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::store::{self, CacheHints, Overlay, PluginNamespace, StoreError};

/// Version of the SDK surface described in `sdk/prelude.d.ts`.
pub const SDK_VERSION: u32 = 0;

/// Longest journal label (`type`), in bytes.
pub const MAX_JOURNAL_TYPE_BYTES: usize = 64;

/// Largest one journal payload, in bytes of canonical JSON.
pub const MAX_JOURNAL_PAYLOAD_BYTES: usize = 16 * 1024;

/// One staged store change: a value to write, or `None` to delete the key.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoreChange {
    /// Store key, validated by [`crate::store`].
    pub key: String,
    /// `Some` writes the key, `None` stages a tombstone.
    pub value: Option<Value>,
}

/// One staged journal record.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct JournalRecord {
    /// Content hash of the package that recorded it, stamped by the host side of the helper.
    ///
    /// The guest never supplies this field: it is copied from the invocation, so a record cannot
    /// be attributed to another package's namespace.
    pub namespace: String,
    /// Local label of the entry. Not an event type and not an envelope.
    #[serde(rename = "type")]
    pub kind: String,
    /// Opaque payload, bounded by [`MAX_JOURNAL_PAYLOAD_BYTES`].
    pub payload: Value,
}

/// One derived cache write.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CacheWrite {
    /// Cache key, validated with the same rules as a store key.
    pub key: String,
    /// Cached value. Losing it must never change a rule outcome.
    pub value: Value,
}

/// Everything one invocation staged, in a deterministic order.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SdkEffects {
    /// Store changes in key order, so equal overlays produce equal batches.
    pub store_changes: Vec<StoreChange>,
    /// Journal records in call order.
    pub journal_records: Vec<JournalRecord>,
    /// Cache writes in call order.
    pub cache_writes: Vec<CacheWrite>,
}

impl SdkEffects {
    /// Whether the batch is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.store_changes.is_empty()
            && self.journal_records.is_empty()
            && self.cache_writes.is_empty()
    }
}

/// Why a reported batch was refused. Codes are stable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SdkReject {
    /// A store change violates a key, value or quota rule.
    Store(StoreError),
    /// The journal label is empty, too long or outside `[a-z0-9._-]`.
    JournalType,
    /// The journal payload is not JSON, too deep or larger than its budget.
    JournalPayload,
    /// The record claims a namespace other than the invocation's.
    JournalNamespace,
    /// A cache key is not a valid key.
    CacheKey,
}

impl SdkReject {
    /// Stable machine-readable code.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Store(error) => error.code(),
            Self::JournalType => "journal_type_invalid",
            Self::JournalPayload => "journal_payload_invalid",
            Self::JournalNamespace => "journal_namespace_invalid",
            Self::CacheKey => "key_invalid",
        }
    }
}

/// Checks a journal label and payload against their budgets and JSON rules.
///
/// The helper stamps the namespace from the invocation; [`validate_effects`] compares a reported
/// record against it, which is where a foreign namespace is refused.
#[must_use]
pub fn journal_problem(kind: &str, payload: &Value) -> Option<SdkReject> {
    if !valid_journal_type(kind) {
        return Some(SdkReject::JournalType);
    }
    match store::canonical_size(payload) {
        Ok(bytes) if bytes <= MAX_JOURNAL_PAYLOAD_BYTES => None,
        // Too large, too deep or not JSON: the record is refused with one payload code, because a
        // journal payload is opaque data rather than a store value with keys and quotas.
        Ok(_) | Err(_) => Some(SdkReject::JournalPayload),
    }
}

/// A cache hint is derived data, but it is still a JSON value with the store's encoding rules:
/// the same size and depth bounds apply, so the helper and the host cannot disagree about it.
fn check_hint(value: &Value) -> Result<(), StoreError> {
    let bytes = store::canonical_size(value)?;
    if bytes > store::MAX_VALUE_BYTES {
        return Err(StoreError::ValueTooLarge);
    }
    Ok(())
}

/// Validates a reported batch against the namespace and the committed rows the guest was given.
///
/// The changes are re-applied to a fresh [`Overlay`], so keys, values and quotas are checked by
/// exactly the code that will perform the commit later. A batch is accepted whole or refused
/// whole; there is no partial acceptance to reason about.
pub fn validate_effects(
    effects: &SdkEffects,
    namespace: &PluginNamespace,
    committed: &BTreeMap<String, Value>,
) -> Result<(), SdkReject> {
    let mut overlay = Overlay::new(namespace.clone(), committed.clone());
    for change in &effects.store_changes {
        match &change.value {
            Some(value) => overlay.set(&change.key, value.clone()),
            None => overlay.delete(&change.key),
        }
        .map_err(SdkReject::Store)?;
    }
    for record in &effects.journal_records {
        if record.namespace != namespace.content_sha256 {
            return Err(SdkReject::JournalNamespace);
        }
        if let Some(problem) = journal_problem(&record.kind, &record.payload) {
            return Err(problem);
        }
    }
    for write in &effects.cache_writes {
        store::validate_key(&write.key).map_err(|_| SdkReject::CacheKey)?;
        check_hint(&write.value).map_err(SdkReject::Store)?;
    }
    Ok(())
}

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

fn valid_journal_type(kind: &str) -> bool {
    let mut bytes = kind.bytes();
    let first = bytes.next();
    !kind.is_empty()
        && kind.len() <= MAX_JOURNAL_TYPE_BYTES
        && !kind.contains("..")
        && first.is_some_and(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        && bytes.all(|byte| {
            byte.is_ascii_lowercase()
                || byte.is_ascii_digit()
                || byte == b'.'
                || byte == b'_'
                || byte == b'-'
        })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;

    const SHA: &str = "00000000000000000000000000000000000000000000000000000000000000aa";

    fn namespace() -> PluginNamespace {
        PluginNamespace::new(SHA, 1).unwrap()
    }

    fn state() -> SdkState {
        SdkState::new(namespace(), BTreeMap::new(), 8, Duration::from_secs(30))
    }

    fn envelope(answer: &str) -> Value {
        serde_json::from_str(answer).unwrap()
    }

    #[test]
    fn a_staged_batch_is_reported_in_a_deterministic_order() {
        let mut state = state();
        state.dispatch("store.set", "b", "2");
        state.dispatch("store.set", "a", "1");
        state.dispatch("store.delete", "c", "");
        state.dispatch("cache.set", "hint", "\"derived\"");
        state.dispatch("journal.record", "trap.triggered", "{\"dc\":13}");
        let effects = state.effects();
        let keys: Vec<&str> = effects
            .store_changes
            .iter()
            .map(|change| change.key.as_str())
            .collect();
        assert_eq!(keys, ["a", "b", "c"]);
        assert_eq!(effects.journal_records[0].namespace, SHA);
        assert_eq!(effects.journal_records[0].kind, "trap.triggered");
        assert_eq!(effects.cache_writes.len(), 1);
        assert!(validate_effects(&effects, &namespace(), &BTreeMap::new()).is_ok());
    }

    #[test]
    fn the_first_refusal_empties_the_whole_batch() {
        let mut state = state();
        assert_eq!(
            envelope(&state.dispatch("store.set", "kept", "1"))["ok"],
            true
        );
        let refused = envelope(&state.dispatch("store.set", "Bad Key", "1"));
        assert_eq!(refused["ok"], false);
        assert_eq!(refused["code"], "key_invalid");
        assert_eq!(state.poisoned(), Some("key_invalid"));
        assert!(state.effects().is_empty());
        // Later calls keep failing instead of silently succeeding.
        let later = envelope(&state.dispatch("store.set", "fine", "1"));
        assert_eq!(later["code"], "key_invalid");
        assert!(state.effects().is_empty());
    }

    #[test]
    fn dice_and_rng_refuse_with_a_stable_code() {
        for operation in ["dice.roll", "rng.next"] {
            let mut state = state();
            let answer = envelope(&state.dispatch(operation, "1d20", "{}"));
            assert_eq!(answer["code"], "rng_unavailable", "{operation}");
            assert_eq!(state.poisoned(), Some("rng_unavailable"));
        }
    }

    #[test]
    fn journal_labels_and_payloads_are_bounded() {
        let mut labels = state();
        assert_eq!(
            envelope(&labels.dispatch("journal.record", "Core.Event", "{}"))["code"],
            "journal_type_invalid"
        );
        assert!(labels.effects().is_empty());

        let mut payloads = state();
        let payload = json!({ "text": "x".repeat(MAX_JOURNAL_PAYLOAD_BYTES) }).to_string();
        assert_eq!(
            envelope(&payloads.dispatch("journal.record", "trap.triggered", &payload))["code"],
            "journal_payload_invalid"
        );
        assert!(payloads.effects().is_empty());
    }

    #[test]
    fn a_reported_batch_is_validated_again_against_the_committed_rows() {
        let effects = SdkEffects {
            store_changes: vec![StoreChange {
                key: "a".to_owned(),
                value: Some(json!(1)),
            }],
            journal_records: vec![JournalRecord {
                namespace: SHA.to_owned(),
                kind: "trap.triggered".to_owned(),
                payload: json!({}),
            }],
            cache_writes: Vec::new(),
        };
        assert!(validate_effects(&effects, &namespace(), &BTreeMap::new()).is_ok());

        let foreign = SdkEffects {
            journal_records: vec![JournalRecord {
                namespace: "b".repeat(64),
                kind: "trap.triggered".to_owned(),
                payload: json!({}),
            }],
            ..SdkEffects::default()
        };
        assert_eq!(
            validate_effects(&foreign, &namespace(), &BTreeMap::new()),
            Err(SdkReject::JournalNamespace)
        );

        let bad_key = SdkEffects {
            store_changes: vec![StoreChange {
                key: "Bad Key".to_owned(),
                value: Some(json!(1)),
            }],
            ..SdkEffects::default()
        };
        assert_eq!(
            validate_effects(&bad_key, &namespace(), &BTreeMap::new()),
            Err(SdkReject::Store(StoreError::KeyInvalid))
        );
    }

    #[test]
    fn a_cache_hint_outside_the_value_rules_is_refused_by_the_host_too() {
        let effects = SdkEffects {
            cache_writes: vec![CacheWrite {
                key: "hint".to_owned(),
                value: json!("x".repeat(store::MAX_VALUE_BYTES + 1)),
            }],
            ..SdkEffects::default()
        };
        assert_eq!(
            validate_effects(&effects, &namespace(), &BTreeMap::new()),
            Err(SdkReject::Store(StoreError::ValueTooLarge))
        );
    }

    #[test]
    fn quotas_are_checked_on_the_resulting_state_not_on_one_write() {
        let mut committed = BTreeMap::new();
        for index in 0..store::MAX_KEYS_PER_PACKAGE {
            committed.insert(format!("key{index}"), json!(1));
        }
        let over = SdkEffects {
            store_changes: vec![StoreChange {
                key: "one-more".to_owned(),
                value: Some(json!(1)),
            }],
            ..SdkEffects::default()
        };
        assert_eq!(
            validate_effects(&over, &namespace(), &committed),
            Err(SdkReject::Store(StoreError::QuotaKeys))
        );
    }
}
