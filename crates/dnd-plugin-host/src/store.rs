//! Staged plugin store and derived cache hints (ADR-0066, EV-3.1).
//!
//! Two different guarantees, deliberately in separate types:
//!
//! - [`Overlay`] is the `ctx.store` side. Writes are staged in memory for one invocation, are
//!   visible to the same invocation (read-your-writes) and are handed to the authoritative
//!   transaction afterwards. Nothing here commits anything: this module has no I/O and no clock.
//! - [`CacheHints`] is the `ctx.cache` side. It is derived data with a TTL; losing all of it must
//!   never change a rule outcome, which is why the rules engine does not read it.
//!
//! Namespaces are keyed by package **content hash**, not by plugin id and version: an id can be
//! reused and a version can be re-published, but a content hash cannot collide. A new content
//! therefore starts with an empty namespace, and an uninstall or upgrade never deletes what the
//! old content wrote.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// One package generation, as the store sees it.
///
/// The hash is owned, not borrowed: the same namespace is used by the SDK state that the helper
/// keeps alive across guest callbacks, and a borrowed slice would tie that state to the request
/// borrow for no gain.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PluginNamespace {
    /// SHA-256 of the package bytes, lowercase hex.
    pub content_sha256: String,
    /// Generation of the loaded content, bumped when the package is replaced.
    pub generation: u64,
}

impl PluginNamespace {
    /// Validates and builds a namespace.
    pub fn new(content_sha256: &str, generation: u64) -> Result<Self, StoreError> {
        if !is_sha256_hex(content_sha256) {
            return Err(StoreError::NamespaceInvalid);
        }
        if generation == 0 {
            return Err(StoreError::NamespaceInvalid);
        }
        Ok(Self {
            content_sha256: content_sha256.to_owned(),
            generation,
        })
    }
}

/// Longest key accepted by the store.
pub const MAX_KEY_BYTES: usize = 128;

/// Most segments (`a.b.c`) a key may have.
pub const MAX_KEY_SEGMENTS: usize = 8;

/// Largest one value, in bytes of canonical JSON.
pub const MAX_VALUE_BYTES: usize = 64 * 1024;

/// Most keys one package may hold inside one campaign.
pub const MAX_KEYS_PER_PACKAGE: usize = 1024;

/// Most bytes one package may hold inside one campaign.
pub const MAX_BYTES_PER_PACKAGE: usize = 1024 * 1024;

/// Deepest nesting accepted inside a value.
pub const MAX_VALUE_DEPTH: u32 = 8;

/// Why a store operation was refused. Codes are stable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreError {
    /// The namespace is not a valid content hash plus a positive generation.
    NamespaceInvalid,
    /// The key is empty, too long, has too many segments or uses a forbidden character.
    KeyInvalid,
    /// The value encodes larger than [`MAX_VALUE_BYTES`].
    ValueTooLarge,
    /// The value nests deeper than [`MAX_VALUE_DEPTH`].
    ValueTooDeep,
    /// The value is not encodable as JSON.
    NotJson,
    /// The package already holds [`MAX_KEYS_PER_PACKAGE`] keys.
    QuotaKeys,
    /// The package would exceed [`MAX_BYTES_PER_PACKAGE`].
    QuotaBytes,
    /// Reported changes are not in strictly increasing, unique key order.
    NonCanonicalChanges,
}

impl StoreError {
    /// Stable machine-readable code.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::NamespaceInvalid => "namespace_invalid",
            Self::KeyInvalid => "key_invalid",
            Self::ValueTooLarge => "value_too_large",
            Self::ValueTooDeep => "value_too_deep",
            Self::NotJson => "not_json",
            Self::QuotaKeys => "quota_keys",
            Self::QuotaBytes => "quota_bytes",
            Self::NonCanonicalChanges => "noncanonical_changes",
        }
    }
}

/// One staged write: a value, or the removal of a key.
#[derive(Clone, Debug, PartialEq)]
enum Staged {
    Value(serde_json::Value),
    Removed,
}

/// Staged reads and writes for one invocation, for one package generation.
///
/// Read-your-writes holds: `get` sees what `set` put there earlier in the same overlay, and a
/// deleted key reads as [`None`] even though the committed row still exists.
#[derive(Clone, Debug)]
pub struct Overlay {
    namespace: PluginNamespace,
    base: BTreeMap<String, serde_json::Value>,
    staged: BTreeMap<String, Staged>,
}

impl Overlay {
    /// A fresh overlay over the committed rows of `namespace`.
    #[must_use]
    pub fn new(namespace: PluginNamespace, committed: BTreeMap<String, serde_json::Value>) -> Self {
        Self {
            namespace,
            base: committed,
            staged: BTreeMap::new(),
        }
    }

    /// The namespace this overlay writes to.
    #[must_use]
    pub fn namespace(&self) -> &PluginNamespace {
        &self.namespace
    }

    /// Reads one key, with read-your-writes and tombstones applied.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&serde_json::Value> {
        match self.staged.get(key) {
            Some(Staged::Removed) => None,
            Some(Staged::Value(value)) => Some(value),
            None => self.base.get(key),
        }
    }

    /// Stages a write. Does not commit anything.
    pub fn set(&mut self, key: &str, value: serde_json::Value) -> Result<(), StoreError> {
        validate_key(key)?;
        check_value(&value)?;
        self.check_quotas(key, &value)?;
        self.staged.insert(key.to_owned(), Staged::Value(value));
        Ok(())
    }

    /// Stages a removal. The key reads as absent inside this overlay at once.
    pub fn delete(&mut self, key: &str) -> Result<(), StoreError> {
        validate_key(key)?;
        self.staged.insert(key.to_owned(), Staged::Removed);
        Ok(())
    }

    /// Whether anything was staged.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.staged.is_empty()
    }

    /// The staged changes in key order, ready for the authoritative transaction.
    ///
    /// `None` means "delete this key"; a value means "write it". Keys are sorted so that two
    /// identical overlays produce identical statements.
    #[must_use]
    pub fn changes(&self) -> Vec<(String, Option<serde_json::Value>)> {
        self.staged
            .iter()
            .map(|(key, staged)| {
                let value = match staged {
                    Staged::Value(value) => Some(value.clone()),
                    Staged::Removed => None,
                };
                (key.clone(), value)
            })
            .collect()
    }

    /// Consumes the overlay, moving staged values without cloning committed or staged rows.
    #[must_use]
    pub fn into_changes(self) -> Vec<(String, Option<serde_json::Value>)> {
        self.staged
            .into_iter()
            .map(|(key, staged)| {
                (
                    key,
                    match staged {
                        Staged::Value(value) => Some(value),
                        Staged::Removed => None,
                    },
                )
            })
            .collect()
    }

    /// The state this overlay would leave behind, for tests and diagnostics.
    #[must_use]
    pub fn resulting_state(&self) -> BTreeMap<String, serde_json::Value> {
        let mut state = self.base.clone();
        for (key, staged) in &self.staged {
            match staged {
                Staged::Value(value) => {
                    state.insert(key.clone(), value.clone());
                }
                Staged::Removed => {
                    state.remove(key);
                }
            }
        }
        state
    }

    /// Enforces per-package quotas against the state this overlay would produce.
    ///
    /// The prospective state is built by actually applying the staged changes plus the incoming
    /// one, so a new key is counted, a replaced key is counted once and a deleted key frees room.
    fn check_quotas(&self, key: &str, value: &serde_json::Value) -> Result<(), StoreError> {
        let mut state = self.resulting_state();
        state.insert(key.to_owned(), value.clone());
        check_state_quotas(&state)
    }
}

/// A report is a final overlay, not a replay of the guest's operation order. Validate each change,
/// then enforce quotas only on the complete resulting namespace; never mutate committed rows.
pub(crate) fn validate_changes<'a>(
    committed: &BTreeMap<String, serde_json::Value>,
    changes: impl IntoIterator<Item = (&'a str, Option<&'a serde_json::Value>)>,
) -> Result<(), StoreError> {
    let mut state = committed.clone();
    let mut previous = None;
    for (key, value) in changes {
        validate_key(key)?;
        if previous.is_some_and(|previous| previous >= key) {
            return Err(StoreError::NonCanonicalChanges);
        }
        previous = Some(key);
        match value {
            Some(value) => {
                check_value(value)?;
                state.insert(key.to_owned(), value.clone());
            }
            None => {
                state.remove(key);
            }
        }
    }
    check_state_quotas(&state)
}

pub(crate) fn check_value(value: &serde_json::Value) -> Result<(), StoreError> {
    let encoded = canonical_size(value)?;
    if encoded > MAX_VALUE_BYTES {
        return Err(StoreError::ValueTooLarge);
    }
    Ok(())
}

fn check_state_quotas(state: &BTreeMap<String, serde_json::Value>) -> Result<(), StoreError> {
    if state.len() > MAX_KEYS_PER_PACKAGE {
        return Err(StoreError::QuotaKeys);
    }
    let mut bytes = 0_usize;
    for value in state.values() {
        bytes = bytes.saturating_add(canonical_size(value)?);
    }
    if bytes > MAX_BYTES_PER_PACKAGE {
        return Err(StoreError::QuotaBytes);
    }
    Ok(())
}

/// A derived cache entry with an expiry.
#[derive(Clone, Debug)]
pub struct CacheHints {
    entries: BTreeMap<String, CacheEntry>,
    capacity: usize,
    ttl: Duration,
}

#[derive(Clone, Debug)]
struct CacheEntry {
    value: serde_json::Value,
    expires_at: Instant,
    last_used: Instant,
}

impl CacheHints {
    /// Hints with `capacity` entries and a `ttl` per entry.
    #[must_use]
    pub fn new(capacity: usize, ttl: Duration) -> Self {
        Self {
            entries: BTreeMap::new(),
            capacity: capacity.max(1),
            ttl,
        }
    }

    /// A hint, if present and not expired. Never authoritative.
    pub fn get(&mut self, key: &str, now: Instant) -> Option<serde_json::Value> {
        let entry = self.entries.get(key)?;
        if now >= entry.expires_at {
            self.entries.remove(key);
            return None;
        }
        let value = entry.value.clone();
        if let Some(entry) = self.entries.get_mut(key) {
            entry.last_used = now;
        }
        Some(value)
    }

    /// Stores a hint, evicting the least recently used entry when full.
    pub fn set(&mut self, key: &str, value: serde_json::Value, now: Instant) {
        if !self.entries.contains_key(key)
            && self.entries.len() >= self.capacity
            && let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.last_used)
                .map(|(key, _)| key.clone())
        {
            self.entries.remove(&oldest);
        }
        self.entries.insert(
            key.to_owned(),
            CacheEntry {
                value,
                expires_at: now + self.ttl,
                last_used: now,
            },
        );
    }

    /// Drops everything, as a restart or an eviction would.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Entries currently held. Expired-but-unread entries still count; `get` removes them.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the cache holds nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

pub(crate) fn validate_key(key: &str) -> Result<(), StoreError> {
    if key.is_empty() || key.len() > MAX_KEY_BYTES {
        return Err(StoreError::KeyInvalid);
    }
    let segments: Vec<&str> = key.split('.').collect();
    if segments.len() > MAX_KEY_SEGMENTS {
        return Err(StoreError::KeyInvalid);
    }
    for segment in segments {
        if segment.is_empty()
            || !segment.bytes().all(|byte| {
                byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_' || byte == b'-'
            })
        {
            return Err(StoreError::KeyInvalid);
        }
    }
    Ok(())
}

/// Size of the canonical JSON encoding, with the same depth rule as the envelope patches.
pub(crate) fn canonical_size(value: &serde_json::Value) -> Result<usize, StoreError> {
    let mut max_depth = 0_u32;
    measure(value, 0, &mut max_depth)?;
    if max_depth > MAX_VALUE_DEPTH {
        return Err(StoreError::ValueTooDeep);
    }
    let bytes = canonical_json(value).ok_or(StoreError::NotJson)?;
    Ok(bytes.len())
}

fn measure(value: &serde_json::Value, depth: u32, max_depth: &mut u32) -> Result<(), StoreError> {
    *max_depth = (*max_depth).max(depth);
    if *max_depth > MAX_VALUE_DEPTH {
        return Err(StoreError::ValueTooDeep);
    }
    match value {
        serde_json::Value::Array(items) => {
            for item in items {
                measure(item, depth + 1, max_depth)?;
            }
        }
        serde_json::Value::Object(map) => {
            for item in map.values() {
                measure(item, depth + 1, max_depth)?;
            }
        }
        serde_json::Value::Number(number) if !number.is_i64() && !number.is_u64() => {
            return Err(StoreError::NotJson);
        }
        _ => {}
    }
    Ok(())
}

/// Compact JSON with sorted keys, so equal values have equal sizes and bytes.
fn canonical_json(value: &serde_json::Value) -> Option<String> {
    let mut out = String::new();
    write_value(&mut out, value)?;
    Some(out)
}

fn write_value(out: &mut String, value: &serde_json::Value) -> Option<()> {
    match value {
        serde_json::Value::Null => out.push_str("null"),
        serde_json::Value::Bool(true) => out.push_str("true"),
        serde_json::Value::Bool(false) => out.push_str("false"),
        serde_json::Value::Number(number) => out.push_str(&number.to_string()),
        serde_json::Value::String(text) => {
            out.push_str(&serde_json::to_string(text).ok()?);
        }
        serde_json::Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_value(out, item)?;
            }
            out.push(']');
        }
        serde_json::Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
            out.push('{');
            for (index, key) in keys.into_iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(key).ok()?);
                out.push(':');
                write_value(out, map.get(key)?)?;
            }
            out.push('}');
        }
    }
    Some(())
}
