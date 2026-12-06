//! Version taxonomy and safe upcasters (EV-2.6, [ADR-0069]).
//!
//! Six different things in this project are called "version". They are not interchangeable, and
//! this module names them as [`VersionKind`] values with the component that owns each constant,
//! instead of inventing another number table: `pluginVersion` is a semver release of a package,
//! `apiVersion` is the SDK surface a package binds to, an object `schemaVersion` is what
//! [`TouchedPatch`](crate::patch::TouchedPatch) already carries, `PROTOCOL_VERSION` is the wire
//! format, a storage migration level belongs to `dnd-db`, and the saved runtime version belongs
//! to `dnd-db` as well ([ADR-0051]). This crate deliberately exposes no runtime or storage
//! version constant: a second source of truth next to `dnd_db::RUNTIME_VERSION` is exactly the
//! defect the taxonomy is meant to prevent.
//!
//! The other half is a pure upcaster registry. A rule converts one *object kind* from version
//! `n` to `n + 1` by adding fields with explicit defaults or removing fields that pass a guard.
//! Nothing here performs I/O, reads a clock or generates randomness; the registry is keyed by the
//! object kind string, so plugin-defined kinds come from the caller rather than a hardcoded list.
//!
//! Two properties are mechanical rather than promised:
//!
//! - **Whole or nothing.** [`upcast`] returns an outcome with the final payload or an error. There
//!   is no partially converted payload to lose; an error carries no data.
//! - **No silent loss.** Adding requires an explicit canonical default (a required field without
//!   one is refused when the rule is inserted), and removing refuses non-empty values and fields
//!   that a guard marks as bound to a sheet form, used by computed/resource mechanics or used by
//!   the visibility policy. An absent field is a documented no-op warning, not a silent success.
//!
//! [ADR-0051]: ../../../docs/adr/0051-runtime-version.md
//! [ADR-0069]: ../../../docs/adr/0069-versioning-and-upcasters.md

use std::collections::BTreeMap;
use std::fmt;

use serde_json::{Map, Value};
use thiserror::Error;

use crate::patch::{self, PatchError};

/// Longest chain one [`upcast`] call will apply before refusing.
pub const MAX_UPCAST_STEPS: usize = 16;

/// Longest object kind name accepted by the registry.
pub const MAX_KIND_BYTES: usize = 64;

/// Which independent version a number describes, and who owns it.
///
/// The variants are documentation with types: none of them is a number, so this module cannot
/// become a second inventory of version constants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VersionKind {
    /// Semver release of a package, owned by the package/manifest layer.
    Plugin,
    /// SDK surface a package binds to, owned by the host SDK contract.
    Api,
    /// Per-object schema version carried by a touched patch.
    ObjectSchema,
    /// Wire protocol format, owned by [`crate::PROTOCOL_VERSION`].
    Protocol,
    /// Database migration level, owned by `dnd-db` migrations.
    Storage,
    /// Saved plugin runtime shape, owned by `dnd_db::RUNTIME_VERSION` (ADR-0051).
    SavedRuntime,
}

impl VersionKind {
    /// Stable machine-readable code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Plugin => "plugin",
            Self::Api => "api",
            Self::ObjectSchema => "object_schema",
            Self::Protocol => "protocol",
            Self::Storage => "storage",
            Self::SavedRuntime => "saved_runtime",
        }
    }

    /// Component that owns the constant, for diagnostics and review.
    #[must_use]
    pub const fn owner(self) -> &'static str {
        match self {
            Self::Plugin => "dnd-plugin manifest",
            Self::Api => "dnd-plugin-host SDK contract",
            Self::ObjectSchema => "touched patch / object model",
            Self::Protocol => "dnd-protocol PROTOCOL_VERSION",
            Self::Storage => "dnd-db migrations",
            Self::SavedRuntime => "dnd-db RUNTIME_VERSION",
        }
    }
}

/// A positive object schema version.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SchemaVersion(u32);

impl SchemaVersion {
    /// Builds a version, refusing zero because no object has schema version zero.
    pub fn new(value: u32) -> Result<Self, UpcastError> {
        if value == 0 {
            return Err(UpcastError::ZeroVersion);
        }
        Ok(Self(value))
    }

    /// The number itself.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }

    fn next(self) -> Result<Self, UpcastError> {
        self.0
            .checked_add(1)
            .map(Self)
            .ok_or(UpcastError::NonContiguousStep {
                from: self.0,
                to: 0,
            })
    }
}

impl fmt::Display for SchemaVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// Why removing a field is refused even when the value looks empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemoveGuard {
    /// Only an absent, `null`, empty string, empty array or empty object may be removed.
    EmptyOrAbsent,
    /// The field holds a reference to another entity; removing it would dangle.
    Referenced,
    /// A computed or resource mechanic (HP, AC, charges) consumes the field.
    RequiredByMechanics,
    /// The visibility policy reads the field.
    RequiredByVisibility,
    /// A sheet form binds the field.
    RequiredByFormBinding,
}

impl RemoveGuard {
    /// Stable machine-readable code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::EmptyOrAbsent => "empty_or_absent",
            Self::Referenced => "field_referenced",
            Self::RequiredByMechanics => "field_required_by_mechanics",
            Self::RequiredByVisibility => "field_required_by_visibility",
            Self::RequiredByFormBinding => "field_required_by_form_binding",
        }
    }
}

/// One declarative change in a rule.
#[derive(Clone, Debug, PartialEq)]
pub enum FieldChange {
    /// Adds a field when it is absent; an existing field is never overwritten.
    Add { path: String, default: Value },
    /// Removes a field that passes `guard` and is empty.
    Remove { path: String, guard: RemoveGuard },
    /// Declares a field the new version requires without supplying a value.
    ///
    /// The upcaster cannot invent a value, so inserting a rule containing this change is refused
    /// with [`UpcastError::MissingDefault`]; it exists so "required, no default" is expressible
    /// and fails closed instead of being silently dropped by a reviewer.
    Require { path: String },
}

impl FieldChange {
    fn path(&self) -> &str {
        match self {
            Self::Add { path, .. } | Self::Remove { path, .. } | Self::Require { path } => path,
        }
    }
}

/// One `n → n + 1` rule for one object kind.
#[derive(Clone, Debug, PartialEq)]
pub struct UpcastRule {
    kind: String,
    from: SchemaVersion,
    to: SchemaVersion,
    content_sha256: Option<String>,
    changes: Vec<FieldChange>,
}

impl UpcastRule {
    /// A rule from `from` to `from + 1`.
    #[must_use]
    pub fn next(kind: &str, from: SchemaVersion) -> Self {
        Self {
            kind: kind.to_owned(),
            from,
            to: SchemaVersion(from.0.saturating_add(1)),
            content_sha256: None,
            changes: Vec::new(),
        }
    }

    /// Pins the rule to the content hash of the package generation it was written for.
    ///
    /// A pinned rule refuses to run for another package content, so a historical conversion is
    /// never applied to a package that never had that shape.
    #[must_use]
    pub fn pinned_to_content(mut self, content_sha256: &str) -> Self {
        self.content_sha256 = Some(content_sha256.to_owned());
        self
    }

    /// Adds a field with an explicit default when the field is absent.
    #[must_use]
    pub fn add_field(mut self, path: &str, default: Value) -> Self {
        self.changes.push(FieldChange::Add {
            path: path.to_owned(),
            default,
        });
        self
    }

    /// Removes a field when it is absent or empty and passes `guard`.
    #[must_use]
    pub fn remove_field(mut self, path: &str, guard: RemoveGuard) -> Self {
        self.changes.push(FieldChange::Remove {
            path: path.to_owned(),
            guard,
        });
        self
    }

    /// Declares a required field with no default; the rule will be refused at insertion.
    #[must_use]
    pub fn require_field(mut self, path: &str) -> Self {
        self.changes.push(FieldChange::Require {
            path: path.to_owned(),
        });
        self
    }

    /// Object kind this rule converts.
    #[must_use]
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// Version the rule reads.
    #[must_use]
    pub const fn from(&self) -> SchemaVersion {
        self.from
    }

    /// Version the rule produces.
    #[must_use]
    pub const fn to(&self) -> SchemaVersion {
        self.to
    }

    /// Content hash the rule is pinned to, if any.
    #[must_use]
    pub fn content_sha256(&self) -> Option<&str> {
        self.content_sha256.as_deref()
    }

    /// Declared changes, in application order.
    #[must_use]
    pub fn changes(&self) -> &[FieldChange] {
        &self.changes
    }
}

/// Rules by object kind and source version.
#[derive(Clone, Debug, Default)]
pub struct UpcastRegistry {
    rules: BTreeMap<(String, u32), UpcastRule>,
}

impl UpcastRegistry {
    /// An empty registry: every object is already at its only known version.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts one rule after checking it can be applied safely.
    pub fn insert(&mut self, rule: UpcastRule) -> Result<(), UpcastError> {
        validate_kind(&rule.kind)?;
        let expected = rule.from.next()?;
        if rule.to != expected {
            return Err(UpcastError::NonContiguousStep {
                from: rule.from.0,
                to: rule.to.0,
            });
        }
        if let Some(hash) = &rule.content_sha256
            && !is_sha256_hex(hash)
        {
            return Err(UpcastError::InvalidContentHash);
        }
        let key = (rule.kind.clone(), rule.from.0);
        if self.rules.contains_key(&key) {
            return Err(UpcastError::DuplicateRule {
                kind: rule.kind.clone(),
                from: rule.from.0,
            });
        }
        validate_changes(&rule.changes)?;
        self.rules.insert(key, rule);
        Ok(())
    }

    /// The highest version reachable for `kind`, or `None` when the kind has no rules.
    ///
    /// A kind with a gap (rules `1→2` and `3→4`) reports `4`; converting from `1` then refuses
    /// with [`UpcastError::MissingRule`] instead of skipping the gap.
    #[must_use]
    pub fn current(&self, kind: &str) -> Option<SchemaVersion> {
        self.rules
            .iter()
            .filter(|((rule_kind, _), _)| rule_kind == kind)
            .map(|(_, rule)| rule.to)
            .max()
    }

    /// Number of registered rules.
    #[must_use]
    pub fn len(&self) -> usize {
        self.rules.len()
    }

    /// Whether no rule is registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    fn rule(&self, kind: &str, from: SchemaVersion) -> Option<&UpcastRule> {
        self.rules.get(&(kind.to_owned(), from.0))
    }
}

/// One object to convert.
#[derive(Clone, Copy, Debug)]
pub struct UpcastRequest<'a> {
    /// Object kind, as the object model spells it (`item`, `character`, …).
    pub kind: &'a str,
    /// Version the payload is stored at.
    pub from: SchemaVersion,
    /// Content hash of the package generation that wrote the payload, when known.
    pub content_sha256: Option<&'a str>,
    /// Field map of the object, keyed by dot-separated path.
    pub payload: &'a Map<String, Value>,
}

/// One applied step of a plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanStep {
    /// Source version.
    pub from: SchemaVersion,
    /// Target version.
    pub to: SchemaVersion,
    /// Field paths the step changed.
    pub changed: Vec<String>,
}

/// A non-fatal observation about one applied step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanWarning {
    /// Stable code.
    pub code: &'static str,
    /// Field path concerned.
    pub path: String,
}

/// What [`upcast`] did, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpcastPlan {
    /// Version the payload was stored at.
    pub from: SchemaVersion,
    /// Version the outcome is at.
    pub to: SchemaVersion,
    /// Steps applied; empty when the payload was already current.
    pub steps: Vec<PlanStep>,
    /// Non-fatal warnings, in application order.
    pub warnings: Vec<PlanWarning>,
}

/// The converted payload and how it was produced.
#[derive(Clone, Debug, PartialEq)]
pub struct UpcastOutcome {
    /// Version the payload is now at.
    pub version: SchemaVersion,
    /// Converted fields.
    pub payload: Map<String, Value>,
    /// Applied plan.
    pub plan: UpcastPlan,
}

impl UpcastOutcome {
    /// The converted payload as a JSON object value.
    #[must_use]
    pub fn payload_value(&self) -> Value {
        Value::Object(self.payload.clone())
    }
}

/// Converts one object payload to the highest version the registry knows.
pub fn upcast(
    registry: &UpcastRegistry,
    request: &UpcastRequest<'_>,
) -> Result<UpcastOutcome, UpcastError> {
    validate_kind(request.kind)?;
    let current = registry
        .current(request.kind)
        .ok_or_else(|| UpcastError::UnknownKind {
            kind: request.kind.to_owned(),
        })?;
    if request.from > current {
        return Err(UpcastError::FutureVersion {
            from: request.from.0,
            current: current.0,
        });
    }
    let mut payload = request.payload.clone();
    let mut version = request.from;
    let mut steps = Vec::new();
    let mut warnings = Vec::new();
    while version < current {
        if steps.len() >= MAX_UPCAST_STEPS {
            return Err(UpcastError::TooManySteps);
        }
        let rule =
            registry
                .rule(request.kind, version)
                .ok_or_else(|| UpcastError::MissingRule {
                    kind: request.kind.to_owned(),
                    from: version.0,
                })?;
        match (rule.content_sha256(), request.content_sha256) {
            (Some(_), None) => {
                return Err(UpcastError::ContentHashRequired {
                    kind: request.kind.to_owned(),
                    from: version.0,
                });
            }
            (Some(expected), Some(actual)) if expected != actual => {
                return Err(UpcastError::ContentHashMismatch {
                    kind: request.kind.to_owned(),
                    from: version.0,
                });
            }
            _ => {}
        }
        let mut changed = Vec::new();
        for change in rule.changes() {
            apply_change(&mut payload, change, &mut warnings)?;
            changed.push(change.path().to_owned());
        }
        steps.push(PlanStep {
            from: version,
            to: rule.to(),
            changed,
        });
        version = rule.to();
    }
    patch::canonical_value(&Value::Object(payload.clone()))
        .map_err(|_| UpcastError::NonCanonicalPayload)?;
    Ok(UpcastOutcome {
        version,
        payload,
        plan: UpcastPlan {
            from: request.from,
            to: version,
            steps,
            warnings,
        },
    })
}

fn apply_change(
    payload: &mut Map<String, Value>,
    change: &FieldChange,
    warnings: &mut Vec<PlanWarning>,
) -> Result<(), UpcastError> {
    match change {
        FieldChange::Add { path, default } => {
            if value_at(payload, path).is_some() {
                warnings.push(PlanWarning {
                    code: "field_already_present",
                    path: path.clone(),
                });
                return Ok(());
            }
            insert_at(payload, path, default.clone())
        }
        FieldChange::Remove { path, guard } => {
            let Some(value) = value_at(payload, path).cloned() else {
                warnings.push(PlanWarning {
                    code: "field_already_absent",
                    path: path.clone(),
                });
                return Ok(());
            };
            if *guard != RemoveGuard::EmptyOrAbsent {
                return Err(UpcastError::FieldNotRemovable {
                    path: path.clone(),
                    guard: guard.code(),
                });
            }
            if !is_empty_value(&value) {
                return Err(UpcastError::RemoveNonEmpty { path: path.clone() });
            }
            remove_at(payload, path);
            Ok(())
        }
        // Refused when the rule is inserted, so a stored registry cannot contain one.
        FieldChange::Require { path } => Err(UpcastError::MissingDefault { path: path.clone() }),
    }
}

fn validate_kind(kind: &str) -> Result<(), UpcastError> {
    if kind.is_empty()
        || kind.len() > MAX_KIND_BYTES
        || !kind.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_' || byte == b'-'
        })
    {
        return Err(UpcastError::InvalidKind);
    }
    Ok(())
}

fn validate_changes(changes: &[FieldChange]) -> Result<(), UpcastError> {
    let mut paths: BTreeMap<String, Value> = BTreeMap::new();
    for change in changes {
        let path = change.path();
        patch::validate_path(path).map_err(|_| UpcastError::InvalidPath(path.to_owned()))?;
        if paths.insert(path.to_owned(), Value::Null).is_some() {
            return Err(UpcastError::DuplicatePath(path.to_owned()));
        }
        if let FieldChange::Add { path, default } = change {
            match patch::canonical_value(default) {
                Ok(_) => {}
                Err(PatchError::Float | PatchError::IntegerOutOfRange | PatchError::TooDeep) => {
                    return Err(UpcastError::NonCanonicalDefault { path: path.clone() });
                }
                Err(_) => return Err(UpcastError::NonCanonicalDefault { path: path.clone() }),
            }
        }
        if matches!(change, FieldChange::Require { .. }) {
            return Err(UpcastError::MissingDefault {
                path: path.to_owned(),
            });
        }
    }
    patch::reject_overlapping(&paths).map_err(|()| UpcastError::AmbiguousPaths)?;
    Ok(())
}

fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn is_empty_value(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(text) => text.is_empty(),
        Value::Array(items) => items.is_empty(),
        Value::Object(map) => map.is_empty(),
        Value::Bool(_) | Value::Number(_) => false,
    }
}

fn split_path(path: &str) -> Vec<&str> {
    path.split('.').collect()
}

fn value_at<'a>(payload: &'a Map<String, Value>, path: &str) -> Option<&'a Value> {
    let parts = split_path(path);
    walk_value(payload, &parts)
}

fn walk_value<'a>(payload: &'a Map<String, Value>, parts: &[&str]) -> Option<&'a Value> {
    let (first, rest) = parts.split_first()?;
    let value = payload.get(*first)?;
    if rest.is_empty() {
        return Some(value);
    }
    value.as_object().and_then(|inner| walk_value(inner, rest))
}

fn insert_at(
    payload: &mut Map<String, Value>,
    path: &str,
    value: Value,
) -> Result<(), UpcastError> {
    let parts = split_path(path);
    let (first, rest) = parts
        .split_first()
        .ok_or_else(|| UpcastError::InvalidPath(path.to_owned()))?;
    if rest.is_empty() {
        payload.insert((*first).to_owned(), value);
        return Ok(());
    }
    let entry = payload
        .entry((*first).to_owned())
        .or_insert_with(|| Value::Object(Map::new()));
    let inner = entry
        .as_object_mut()
        .ok_or_else(|| UpcastError::PathConflict {
            path: path.to_owned(),
        })?;
    insert_at(inner, &rest.join("."), value)
}

fn remove_at(payload: &mut Map<String, Value>, path: &str) {
    let parts = split_path(path);
    let Some((first, rest)) = parts.split_first() else {
        return;
    };
    if rest.is_empty() {
        payload.remove(*first);
        return;
    }
    if let Some(Value::Object(inner)) = payload.get_mut(*first) {
        remove_at(inner, &rest.join("."));
    }
}

/// Why a rule or a conversion was refused. Codes are stable.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum UpcastError {
    /// Schema version zero.
    #[error("an object schema version must be positive")]
    ZeroVersion,
    /// Object kind is empty, too long or uses a forbidden character.
    #[error("invalid object kind")]
    InvalidKind,
    /// A rule does not go exactly one version forward.
    #[error("a rule must convert {from} to {} exactly", from + 1)]
    NonContiguousStep {
        /// Version the rule starts at.
        from: u32,
        /// Version it claims to produce.
        to: u32,
    },
    /// Two rules start at the same kind and version.
    #[error("a rule for {kind} from {from} already exists")]
    DuplicateRule {
        /// Object kind.
        kind: String,
        /// Source version.
        from: u32,
    },
    /// The pinned content hash is not 64 lowercase hex characters.
    #[error("the pinned content hash is not a SHA-256 hex string")]
    InvalidContentHash,
    /// A field path is malformed.
    #[error("invalid field path `{0}`")]
    InvalidPath(String),
    /// Two changes name the same path.
    #[error("two changes name the same path `{0}`")]
    DuplicatePath(String),
    /// One change path is a prefix of another.
    #[error("one change path is a prefix of another")]
    AmbiguousPaths,
    /// A required field was declared without a default.
    #[error("the required field `{path}` has no default")]
    MissingDefault {
        /// Field path.
        path: String,
    },
    /// An added field's default is not a canonical JSON value.
    #[error("the default for `{path}` is not canonical")]
    NonCanonicalDefault {
        /// Field path.
        path: String,
    },
    /// No rule mentions this object kind.
    #[error("the registry has no rules for kind `{kind}`")]
    UnknownKind {
        /// Object kind.
        kind: String,
    },
    /// The payload is newer than the highest known version.
    #[error("version {from} is newer than the known version {current}")]
    FutureVersion {
        /// Stored version.
        from: u32,
        /// Highest known version.
        current: u32,
    },
    /// The chain has a gap at this version.
    #[error("no rule converts {kind} from {from}")]
    MissingRule {
        /// Object kind.
        kind: String,
        /// Version with no rule.
        from: u32,
    },
    /// A pinned rule needs the package content hash.
    #[error("the rule for {kind} from {from} is pinned to a package content hash")]
    ContentHashRequired {
        /// Object kind.
        kind: String,
        /// Source version.
        from: u32,
    },
    /// The package content hash does not match the pinned one.
    #[error("the rule for {kind} from {from} belongs to another package content")]
    ContentHashMismatch {
        /// Object kind.
        kind: String,
        /// Source version.
        from: u32,
    },
    /// An intermediate path holds a non-object value.
    #[error("a parent of `{path}` is not an object")]
    PathConflict {
        /// Field path.
        path: String,
    },
    /// A guard forbids removing the field.
    #[error("`{path}` cannot be removed ({guard})")]
    FieldNotRemovable {
        /// Field path.
        path: String,
        /// Guard code.
        guard: &'static str,
    },
    /// The field is still populated.
    #[error("`{path}` is not empty")]
    RemoveNonEmpty {
        /// Field path.
        path: String,
    },
    /// The chain is longer than [`MAX_UPCAST_STEPS`].
    #[error("the conversion needs more than {MAX_UPCAST_STEPS} steps")]
    TooManySteps,
    /// The converted payload cannot be hashed canonically.
    #[error("the converted payload is not canonical JSON")]
    NonCanonicalPayload,
}

impl UpcastError {
    /// Stable machine-readable code.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::ZeroVersion => "zero_version",
            Self::InvalidKind => "invalid_kind",
            Self::NonContiguousStep { .. } => "non_contiguous_step",
            Self::DuplicateRule { .. } => "duplicate_rule",
            Self::InvalidContentHash => "invalid_content_hash",
            Self::InvalidPath(_) => "invalid_path",
            Self::DuplicatePath(_) => "duplicate_path",
            Self::AmbiguousPaths => "ambiguous_paths",
            Self::MissingDefault { .. } => "missing_default",
            Self::NonCanonicalDefault { .. } => "non_canonical_default",
            Self::UnknownKind { .. } => "unknown_kind",
            Self::FutureVersion { .. } => "future_version",
            Self::MissingRule { .. } => "missing_rule",
            Self::ContentHashRequired { .. } => "content_hash_required",
            Self::ContentHashMismatch { .. } => "content_hash_mismatch",
            Self::PathConflict { .. } => "path_conflict",
            Self::FieldNotRemovable { guard, .. } => guard,
            Self::RemoveNonEmpty { .. } => "remove_non_empty",
            Self::TooManySteps => "too_many_steps",
            Self::NonCanonicalPayload => "non_canonical_payload",
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;
    use serde_json::json;

    fn version(value: u32) -> SchemaVersion {
        SchemaVersion::new(value).unwrap()
    }

    fn payload(value: Value) -> Map<String, Value> {
        value.as_object().unwrap().clone()
    }

    fn rule() -> UpcastRule {
        UpcastRule::next("item", version(1)).add_field("weight", json!(0))
    }

    fn run(
        registry: &UpcastRegistry,
        from: u32,
        value: Value,
    ) -> Result<UpcastOutcome, UpcastError> {
        upcast(
            registry,
            &UpcastRequest {
                kind: "item",
                from: version(from),
                content_sha256: None,
                payload: &payload(value),
            },
        )
    }

    #[test]
    fn a_rule_adds_a_default_and_reports_one_step() {
        let mut registry = UpcastRegistry::new();
        registry.insert(rule()).unwrap();
        let outcome = run(&registry, 1, json!({"name": "Rope"})).unwrap();
        assert_eq!(outcome.version, version(2));
        assert_eq!(outcome.payload["weight"], json!(0));
        assert_eq!(outcome.payload["name"], json!("Rope"));
        assert_eq!(outcome.plan.steps.len(), 1);
        assert_eq!(outcome.plan.steps[0].changed, ["weight"]);
        assert!(registry.current("item") == Some(version(2)));
    }

    #[test]
    fn an_already_current_payload_is_returned_unchanged() {
        let mut registry = UpcastRegistry::new();
        registry.insert(rule()).unwrap();
        let outcome = run(&registry, 2, json!({"name": "Rope", "weight": 1})).unwrap();
        assert!(outcome.plan.steps.is_empty());
        assert_eq!(outcome.payload["weight"], json!(1));
    }

    #[test]
    fn a_rule_must_move_exactly_one_version() {
        let mut registry = UpcastRegistry::new();
        let from = version(1);
        let mut broken = UpcastRule::next("item", from);
        broken.to = version(3);
        assert_eq!(
            registry.insert(broken).unwrap_err().code(),
            "non_contiguous_step"
        );
    }

    #[test]
    fn a_required_field_without_default_is_refused_at_insertion() {
        let mut registry = UpcastRegistry::new();
        let refused = registry.insert(UpcastRule::next("item", version(1)).require_field("weight"));
        assert_eq!(refused.unwrap_err().code(), "missing_default");
        assert!(registry.is_empty());
    }

    #[test]
    fn a_float_default_is_not_canonical() {
        let mut registry = UpcastRegistry::new();
        let refused =
            registry.insert(UpcastRule::next("item", version(1)).add_field("weight", json!(1.5)));
        assert_eq!(refused.unwrap_err().code(), "non_canonical_default");
    }

    #[test]
    fn an_unknown_kind_and_a_future_version_are_refused() {
        let registry = UpcastRegistry::new();
        let unknown = run(&registry, 1, json!({})).unwrap_err();
        assert_eq!(unknown.code(), "unknown_kind");

        let mut registry = UpcastRegistry::new();
        registry.insert(rule()).unwrap();
        let future = run(&registry, 5, json!({})).unwrap_err();
        assert_eq!(future.code(), "future_version");
    }

    #[test]
    fn removing_a_populated_field_is_refused() {
        let mut registry = UpcastRegistry::new();
        registry
            .insert(
                UpcastRule::next("item", version(1))
                    .remove_field("legacy", RemoveGuard::EmptyOrAbsent),
            )
            .unwrap();
        let refused = run(&registry, 1, json!({"legacy": "still here"})).unwrap_err();
        assert_eq!(refused.code(), "remove_non_empty");
    }

    #[test]
    fn a_guard_refuses_removal_with_its_own_code() {
        for guard in [
            RemoveGuard::Referenced,
            RemoveGuard::RequiredByMechanics,
            RemoveGuard::RequiredByVisibility,
            RemoveGuard::RequiredByFormBinding,
        ] {
            let mut registry = UpcastRegistry::new();
            registry
                .insert(UpcastRule::next("item", version(1)).remove_field("legacy", guard))
                .unwrap();
            let refused = run(&registry, 1, json!({"legacy": null})).unwrap_err();
            assert_eq!(refused.code(), guard.code());
        }
    }
}
