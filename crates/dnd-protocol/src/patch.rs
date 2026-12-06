//! Specified event envelope and `touched` patches (EV-2.1, [ADR-0064]).
//!
//! This module is a pure, self-contained specification: it is deliberately **not** wired into
//! [`Event`](crate::Event) or [`EventBatch`](crate::EventBatch), carries no `specta` derives and
//! changes no wire type. `docs/new.md` states the invariant as `hash(before) ==
//! current_projection_state`, which cannot hold: `before` holds only the changed leaves while a
//! state hash covers a whole object. The rule this module enforces instead is:
//!
//! > For a patch `{ object, id, schemaVersion, fields[] }`, the expected bytes are the canonical
//! > encoding of `before`; the actual bytes are the same canonical encoding of **the same fields**
//! > projected from the current object. Full state never enters the comparison.
//!
//! Canonical form (the bytes that are hashed):
//!
//! - object keys sorted by UTF-8 bytes, compact separators, no insignificant whitespace;
//! - integers only, within the JavaScript-safe range `±(2^53 − 1)`; a float is a refusal;
//! - arrays keep their order; `null` is an explicit value and differs from a missing field;
//! - deletion is expressed by [`PatchKind::Deleted`], never by a `null` marker, so that `null` can
//!   keep meaning "explicitly null".
//!
//! [ADR-0064]: ../../../docs/adr/0064-event-envelope.md

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

/// Format version of the patch shape below.
pub const PATCH_FORMAT_VERSION: u8 = 1;

/// Largest JavaScript-safe integer (`2^53 − 1`), as an absolute value.
pub const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_991;

/// Deepest nesting a canonical value may have.
pub const MAX_DEPTH: u32 = 32;

/// Longest field path, in bytes.
pub const MAX_PATH_BYTES: usize = 128;

/// Largest number of segments in one field path.
pub const MAX_PATH_SEGMENTS: usize = 8;

/// Largest number of changed fields in one patch.
pub const MAX_PATCH_FIELDS: usize = 4096;

/// Largest canonical encoding one patch may produce.
pub const MAX_PATCH_BYTES: usize = 256 * 1024;

/// SHA-256 of canonical bytes, lowercase hex.
///
/// Same encoding as [`PayloadHash`](crate::PayloadHash); kept as its own type so that a projection
/// hash is never confused with an intent payload hash at a call site.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PatchHash(pub [u8; 32]);

impl PatchHash {
    /// Lowercase hex, 64 characters.
    #[must_use]
    pub fn to_hex(&self) -> String {
        self.0
            .iter()
            .fold(String::with_capacity(64), |mut out, byte| {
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

/// What kind of change a patch describes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PatchKind {
    /// The object did not exist; `before` is empty.
    Created,
    /// Some leaves changed; `before` and `after` hold the same paths.
    Updated,
    /// The last-write-wins position changed; the paths are exactly `x` and `y`.
    Moved,
    /// The object is gone; `after` is empty and the deleted paths are listed in `before`.
    Deleted,
    /// A single non-entity value changed (for example the game clock).
    Scalar,
}

/// One changed object, as the envelope carries it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TouchedPatch {
    /// Object family: `character`, `token`, `map`, `item`, `combat`, and so on.
    pub object: String,
    /// Entity id, as its wire form.
    pub id: String,
    /// Schema version of the object this patch was produced against.
    pub schema_version: u32,
    /// What kind of change this is.
    pub kind: PatchKind,
    /// Changed leaves before the change; keyed by dot-separated field path.
    #[serde(default)]
    pub before: BTreeMap<String, serde_json::Value>,
    /// Changed leaves after the change; keyed by dot-separated field path.
    #[serde(default)]
    pub after: BTreeMap<String, serde_json::Value>,
}

/// Why a patch, a field path or a value was refused.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PatchError {
    /// Nothing actually changed.
    #[error("a patch must touch at least one field")]
    EmptyFields,
    /// Too many changed fields.
    #[error("a patch touches more than {MAX_PATCH_FIELDS} fields")]
    TooManyFields,
    /// The canonical encoding is too large.
    #[error("the canonical patch exceeds {MAX_PATCH_BYTES} bytes")]
    TooLarge,
    /// A field path is malformed.
    #[error("invalid field path `{0}`")]
    InvalidPath(String),
    /// `before` and `after` list different paths.
    #[error("before and after must name the same field paths")]
    PathMismatch,
    /// The kind and the before/after contents disagree.
    #[error("patch kind `{0}` does not match its before/after contents")]
    KindMismatch(&'static str),
    /// The schema version is zero.
    #[error("schema version must be positive")]
    InvalidSchemaVersion,
    /// The object or id is empty or too long.
    #[error("invalid object reference")]
    InvalidReference,
    /// An object appears twice in the same envelope.
    #[error("the same object is patched twice")]
    DuplicateObject,
    /// A value is a float; only integers are canonical.
    #[error("a float is not a canonical value")]
    Float,
    /// An integer outside the JavaScript-safe range.
    #[error("an integer is outside the JavaScript-safe range")]
    IntegerOutOfRange,
    /// A value nests deeper than [`MAX_DEPTH`].
    #[error("a value nests too deeply")]
    TooDeep,
    /// The canonical encoder met something it cannot encode.
    #[error("the value cannot be encoded canonically")]
    Unencodable,
    /// The current object is not a JSON object.
    #[error("the current object is not a JSON object")]
    NotAnObject,
    /// One field path is a prefix of another, so a value has two canonical spellings.
    #[error("one field path is a prefix of another")]
    AmbiguousPaths,
}

/// Result of comparing a patch's `before` with the current object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeforeCheck {
    /// The recorded `before` equals the same projection of the current object.
    Match,
    /// They differ; the write must stop with `state_diverged` (ADR-0064).
    Diverged {
        /// Hash of the recorded `before`.
        expected: PatchHash,
        /// Hash of the same fields projected from the current object.
        actual: PatchHash,
    },
}

impl TouchedPatch {
    /// Builds a patch and validates its shape.
    pub fn new(
        object: impl Into<String>,
        id: impl Into<String>,
        schema_version: u32,
        kind: PatchKind,
        before: BTreeMap<String, serde_json::Value>,
        after: BTreeMap<String, serde_json::Value>,
    ) -> Result<Self, PatchError> {
        let patch = Self {
            object: object.into(),
            id: id.into(),
            schema_version,
            kind,
            before,
            after,
        };
        patch.validate()?;
        Ok(patch)
    }

    /// Checks the structural rules of the patch.
    pub fn validate(&self) -> Result<(), PatchError> {
        if self.schema_version == 0 {
            return Err(PatchError::InvalidSchemaVersion);
        }
        if self.object.is_empty()
            || self.object.len() > 64
            || self.id.is_empty()
            || self.id.len() > 128
        {
            return Err(PatchError::InvalidReference);
        }
        if self.before.len() + self.after.len() > MAX_PATCH_FIELDS {
            return Err(PatchError::TooManyFields);
        }
        for path in self.before.keys().chain(self.after.keys()) {
            validate_path(path)?;
        }
        reject_overlapping(&self.before).map_err(|()| PatchError::AmbiguousPaths)?;
        reject_overlapping(&self.after).map_err(|()| PatchError::AmbiguousPaths)?;
        match self.kind {
            PatchKind::Created => {
                if !self.before.is_empty() || self.after.is_empty() {
                    return Err(PatchError::KindMismatch(
                        "created needs before empty, after set",
                    ));
                }
            }
            PatchKind::Deleted => {
                if self.before.is_empty() || !self.after.is_empty() {
                    return Err(PatchError::KindMismatch(
                        "deleted needs before set, after empty",
                    ));
                }
            }
            PatchKind::Updated => {
                if self.before.is_empty() || self.after.is_empty() {
                    return Err(PatchError::EmptyFields);
                }
            }
            PatchKind::Moved => {
                let moved: BTreeSet<&str> = self.before.keys().map(String::as_str).collect();
                if moved != BTreeSet::from(["x", "y"]) {
                    return Err(PatchError::KindMismatch("moved needs exactly x and y"));
                }
            }
            PatchKind::Scalar => {
                if self.before.len() != 1 {
                    return Err(PatchError::KindMismatch("scalar needs exactly one field"));
                }
            }
        }
        if self.kind != PatchKind::Created && self.kind != PatchKind::Deleted {
            let before: BTreeSet<&String> = self.before.keys().collect();
            let after: BTreeSet<&String> = self.after.keys().collect();
            if before != after {
                return Err(PatchError::PathMismatch);
            }
        }
        Ok(())
    }

    /// Canonical bytes of this patch, the form that is hashed and compared.
    pub fn canonical(&self) -> Result<Vec<u8>, PatchError> {
        self.validate()?;
        let mut writer = Canonical::new();
        writer.raw("{");
        writer.key("after")?;
        writer.map(&self.after)?;
        writer.raw(",\"before\":");
        writer.map(&self.before)?;
        writer.raw(",\"id\":");
        writer.string(&self.id)?;
        writer.raw(",\"kind\":");
        writer.string(kind_name(self.kind))?;
        writer.raw(",\"object\":");
        writer.string(&self.object)?;
        writer.raw(",\"schemaVersion\":");
        writer.raw(&self.schema_version.to_string());
        writer.raw("}");
        writer.finish()
    }

    /// Hash of the canonical bytes.
    pub fn hash(&self) -> Result<PatchHash, PatchError> {
        Ok(hash_bytes(&self.canonical()?))
    }

    /// Compares `before` with the same fields projected from `current`.
    ///
    /// `current` is the object the patch applies to; if it is absent (`None`), only a
    /// [`PatchKind::Created`] patch can match, and only with an empty `before`.
    pub fn check_before(
        &self,
        current: Option<&serde_json::Value>,
    ) -> Result<BeforeCheck, PatchError> {
        self.validate()?;
        let expected = canonical_map(&self.before)?;
        if self.before.is_empty() {
            return Ok(BeforeCheck::Match);
        }
        let current = current.ok_or(PatchError::NotAnObject)?;
        let projected = project(&self.before, current)?;
        let actual = canonical_map(&projected)?;
        if actual == expected {
            Ok(BeforeCheck::Match)
        } else {
            Ok(BeforeCheck::Diverged {
                expected: hash_bytes(&expected),
                actual: hash_bytes(&actual),
            })
        }
    }

    /// Keeps only the leaves a recipient may see, or drops the patch.
    ///
    /// The predicate receives the **full** dot path, not a root segment: the snapshot policy
    /// (ADR-0049) filters nested sheet fields, and a root-only filter would leak a hidden leaf
    /// under a visible root such as `sheet_json`.
    pub fn retain_visible(&self, is_visible: impl Fn(&str) -> bool) -> Option<Self> {
        let keep = |patch: &BTreeMap<String, serde_json::Value>| {
            patch
                .iter()
                .filter(|(path, _)| is_visible(path))
                .map(|(path, value)| (path.clone(), value.clone()))
                .collect::<BTreeMap<_, _>>()
        };
        let filtered = Self {
            object: self.object.clone(),
            id: self.id.clone(),
            schema_version: self.schema_version,
            kind: self.kind,
            before: keep(&self.before),
            after: keep(&self.after),
        };
        // A filtered patch must stay a valid patch: hiding one coordinate of a move drops the
        // whole move instead of emitting a shape that cannot be validated or hashed.
        if filtered.is_empty() || filtered.validate().is_err() {
            return None;
        }
        Some(filtered)
    }

    /// Whether the recipient may see any changed field at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.before.is_empty() && self.after.is_empty()
    }
}

/// A whole envelope: one actor change and the objects it touched.
///
/// Sequenced facts are outside the patch itself; `seq`, actor, time and plugin provenance are
/// carried by the envelope that will wrap these patches in EV-2.2.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TouchedEnvelope {
    /// Format version of this envelope.
    pub format: u8,
    /// One entry per touched object, in patch order.
    pub touched: Vec<TouchedPatch>,
}

impl TouchedEnvelope {
    /// Builds an envelope, refusing an empty or duplicated set of objects.
    pub fn new(touched: Vec<TouchedPatch>) -> Result<Self, PatchError> {
        if touched.is_empty() {
            return Err(PatchError::EmptyFields);
        }
        let mut seen = BTreeSet::new();
        for patch in &touched {
            patch.validate()?;
            if !seen.insert((patch.object.as_str(), patch.id.as_str())) {
                return Err(PatchError::DuplicateObject);
            }
        }
        Ok(Self {
            format: PATCH_FORMAT_VERSION,
            touched,
        })
    }

    /// Whether every patch matches the current state.
    pub fn check_before(
        &self,
        mut current: impl FnMut(&str, &str) -> Option<serde_json::Value>,
    ) -> Result<BeforeCheck, PatchError> {
        for patch in &self.touched {
            let state = current(&patch.object, &patch.id);
            if let BeforeCheck::Diverged { expected, actual } =
                patch.check_before(state.as_ref())?
            {
                return Ok(BeforeCheck::Diverged { expected, actual });
            }
        }
        Ok(BeforeCheck::Match)
    }

    /// Recipient-scoped copy; patches that lose every field are dropped, so a fully hidden object
    /// leaves no trace except the sequence number its event still occupies.
    #[must_use]
    pub fn retain_visible(&self, is_visible: impl Fn(&str, &str, &str) -> bool) -> Self {
        let touched = self
            .touched
            .iter()
            .filter_map(|patch| {
                // Full path, so nested sheet leaves are filtered exactly as the snapshot is.
                patch.retain_visible(|path| is_visible(&patch.object, &patch.id, path))
            })
            .collect();
        Self {
            format: self.format,
            touched,
        }
    }
}

/// Parses a canonical patch and re-checks that its bytes round-trip.
///
/// A patch whose canonical form differs from the input bytes was never produced by this encoder;
/// accepting it would make two different byte strings hash differently for the same content.
pub fn parse_canonical(bytes: &[u8]) -> Result<TouchedPatch, PatchError> {
    let patch: TouchedPatch = serde_json::from_slice(bytes).map_err(|_| PatchError::Unencodable)?;
    if patch.canonical()? != bytes {
        return Err(PatchError::Unencodable);
    }
    Ok(patch)
}

/// Parses an envelope and applies the same structural rules as [`TouchedEnvelope::new`].
///
/// Deserializing straight into the type would skip those rules, so this is the entry point a
/// reader should use: it checks the format version and refuses empty or duplicated objects.
pub fn parse_envelope(bytes: &[u8]) -> Result<TouchedEnvelope, PatchError> {
    let envelope: TouchedEnvelope =
        serde_json::from_slice(bytes).map_err(|_| PatchError::Unencodable)?;
    if envelope.format != PATCH_FORMAT_VERSION {
        return Err(PatchError::Unencodable);
    }
    TouchedEnvelope::new(envelope.touched)
}

/// Canonical encoding of an arbitrary JSON value, used by fixtures and tests.
pub fn canonical_value(value: &serde_json::Value) -> Result<Vec<u8>, PatchError> {
    let mut writer = Canonical::new();
    writer.value(value, 0)?;
    writer.finish()
}

fn kind_name(kind: PatchKind) -> &'static str {
    match kind {
        PatchKind::Created => "created",
        PatchKind::Updated => "updated",
        PatchKind::Moved => "moved",
        PatchKind::Deleted => "deleted",
        PatchKind::Scalar => "scalar",
    }
}

/// Rejects `a` together with `a.b`: the same value would then have two canonical spellings.
pub(crate) fn reject_overlapping(paths: &BTreeMap<String, serde_json::Value>) -> Result<(), ()> {
    let mut ordered: Vec<&String> = paths.keys().collect();
    ordered.sort_unstable();
    for (index, path) in ordered.iter().enumerate() {
        if let Some(next) = ordered.get(index + 1)
            && next.starts_with(path.as_str())
            && next.as_bytes().get(path.len()) == Some(&b'.')
        {
            return Err(());
        }
    }
    Ok(())
}

pub(crate) fn validate_path(path: &str) -> Result<(), PatchError> {
    if path.is_empty() || path.len() > MAX_PATH_BYTES {
        return Err(PatchError::InvalidPath(path.to_owned()));
    }
    let segments: Vec<&str> = path.split('.').collect();
    if segments.len() > MAX_PATH_SEGMENTS {
        return Err(PatchError::InvalidPath(path.to_owned()));
    }
    for segment in segments {
        if segment.is_empty()
            || !segment
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
        {
            return Err(PatchError::InvalidPath(path.to_owned()));
        }
    }
    Ok(())
}

/// Sorts keys by UTF-8 bytes, which is what "sorted" means for the canonical form.
fn sorted_keys(map: &serde_json::Map<String, serde_json::Value>) -> Vec<&String> {
    let mut keys: Vec<&String> = map.keys().collect();
    keys.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    keys
}

fn sorted_paths(map: &BTreeMap<String, serde_json::Value>) -> Vec<&String> {
    let mut keys: Vec<&String> = map.keys().collect();
    keys.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    keys
}

fn canonical_map(map: &BTreeMap<String, serde_json::Value>) -> Result<Vec<u8>, PatchError> {
    let mut writer = Canonical::new();
    write_path_map(&mut writer, map)?;
    writer.finish()
}

fn write_path_map(
    writer: &mut Canonical,
    map: &BTreeMap<String, serde_json::Value>,
) -> Result<(), PatchError> {
    writer.raw("{");
    for (index, path) in sorted_paths(map).into_iter().enumerate() {
        if index > 0 {
            writer.raw(",");
        }
        writer.key(path)?;
        let value = map.get(path).ok_or(PatchError::Unencodable)?;
        writer.value(value, 0)?;
    }
    writer.raw("}");
    Ok(())
}

/// Projects the given paths from `current`; a missing path stays absent.
fn project(
    fields: &BTreeMap<String, serde_json::Value>,
    current: &serde_json::Value,
) -> Result<BTreeMap<String, serde_json::Value>, PatchError> {
    let mut projected = BTreeMap::new();
    for path in fields.keys() {
        if let Some(value) = lookup(current, path) {
            projected.insert(path.clone(), value.clone());
        }
    }
    Ok(projected)
}

fn lookup<'a>(value: &'a serde_json::Value, path: &str) -> Option<&'a serde_json::Value> {
    let mut cursor = value;
    for segment in path.split('.') {
        cursor = cursor.as_object()?.get(segment)?;
    }
    Some(cursor)
}

fn hash_bytes(bytes: &[u8]) -> PatchHash {
    use sha2::{Digest, Sha256};
    PatchHash(Sha256::digest(bytes).into())
}

/// Bounded canonical writer.
struct Canonical {
    out: String,
}

impl Canonical {
    fn new() -> Self {
        Self { out: String::new() }
    }

    fn finish(self) -> Result<Vec<u8>, PatchError> {
        if self.out.len() > MAX_PATCH_BYTES {
            return Err(PatchError::TooLarge);
        }
        Ok(self.out.into_bytes())
    }

    fn raw(&mut self, text: &str) {
        self.out.push_str(text);
    }

    fn key(&mut self, key: &str) -> Result<(), PatchError> {
        self.string(key)?;
        self.out.push(':');
        Ok(())
    }

    fn string(&mut self, value: &str) -> Result<(), PatchError> {
        // `serde_json` escapes quotes, backslashes and control characters, which is the minimum
        // JSON requires; it leaves other characters as UTF-8.
        let encoded = serde_json::to_string(value).map_err(|_| PatchError::Unencodable)?;
        self.out.push_str(&encoded);
        Ok(())
    }

    fn map(&mut self, map: &BTreeMap<String, serde_json::Value>) -> Result<(), PatchError> {
        write_path_map(self, map)
    }

    fn value(&mut self, value: &serde_json::Value, depth: u32) -> Result<(), PatchError> {
        if depth > MAX_DEPTH {
            return Err(PatchError::TooDeep);
        }
        match value {
            serde_json::Value::Null => self.raw("null"),
            serde_json::Value::Bool(flag) => {
                self.raw(if *flag { "true" } else { "false" });
            }
            serde_json::Value::Number(number) => {
                if let Some(int) = number.as_i64() {
                    if int.unsigned_abs() > MAX_SAFE_INTEGER {
                        return Err(PatchError::IntegerOutOfRange);
                    }
                    self.raw(&int.to_string());
                } else if let Some(uint) = number.as_u64() {
                    if uint > MAX_SAFE_INTEGER {
                        return Err(PatchError::IntegerOutOfRange);
                    }
                    self.raw(&uint.to_string());
                } else {
                    return Err(PatchError::Float);
                }
            }
            serde_json::Value::String(text) => self.string(text)?,
            serde_json::Value::Array(items) => {
                self.raw("[");
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        self.raw(",");
                    }
                    self.value(item, depth + 1)?;
                }
                self.raw("]");
            }
            serde_json::Value::Object(map) => {
                self.raw("{");
                for (index, key) in sorted_keys(map).into_iter().enumerate() {
                    if index > 0 {
                        self.raw(",");
                    }
                    self.key(key)?;
                    let inner = map.get(key).ok_or(PatchError::Unencodable)?;
                    self.value(inner, depth + 1)?;
                }
                self.raw("}");
            }
        }
        Ok(())
    }
}
