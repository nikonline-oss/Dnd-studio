//! Staged effect types and their helper report encoding.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::store::StoreError;

/// Longest journal label (`type`), in bytes.
pub const MAX_JOURNAL_TYPE_BYTES: usize = 64;

/// Largest one journal payload, in bytes of canonical JSON.
pub const MAX_JOURNAL_PAYLOAD_BYTES: usize = 16 * 1024;

/// One staged store change: a value to write, or `None` to delete the key.
#[derive(Clone, Debug, PartialEq)]
pub struct StoreChange {
    /// Store key, validated by [`crate::store`].
    pub key: String,
    /// `Some` writes the key, `None` stages a tombstone.
    pub value: Option<Value>,
}

// One schema for borrowed serialization and owned deserialization. A JSON null is a set value,
// never a tombstone; legacy reports cannot be upcast because their null was ambiguous.
#[derive(Deserialize, Serialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum StoreChangeWire<K, V> {
    Set { key: K, value: V },
    Delete { key: K },
}

impl Serialize for StoreChange {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let wire = match &self.value {
            Some(value) => StoreChangeWire::Set {
                key: self.key.as_str(),
                value,
            },
            None => StoreChangeWire::Delete {
                key: self.key.as_str(),
            },
        };
        wire.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for StoreChange {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(
            match StoreChangeWire::<String, Value>::deserialize(deserializer)? {
                StoreChangeWire::Set { key, value } => Self {
                    key,
                    value: Some(value),
                },
                StoreChangeWire::Delete { key } => Self { key, value: None },
            },
        )
    }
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

/// One dice draw the guest asked for, as the helper evaluated it.
///
/// The roll is the same type the core uses ([`dnd_dice::Roll`]), so a re-verification compares the
/// whole result — every die face, the modifier and the total — and a substitution with the same
/// total cannot slip through.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DiceDraw {
    /// The expression exactly as the guest passed it.
    pub expression: String,
    /// Byte offset in the pad where this draw started.
    pub offset: usize,
    /// Pad bytes this draw consumed. Rejection sampling makes it data-dependent, so it is
    /// recorded rather than assumed to be eight per die.
    pub bytes: usize,
    /// Evaluated roll, in the crate's own serde form.
    pub roll: dnd_dice::Roll,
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
    /// Dice draws in call order (ADR-0074).
    #[serde(default)]
    pub dice_draws: Vec<DiceDraw>,
}

impl SdkEffects {
    /// Whether the batch is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.store_changes.is_empty()
            && self.journal_records.is_empty()
            && self.cache_writes.is_empty()
            && self.dice_draws.is_empty()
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
    /// The reported batch exceeds the invocation's effect count or byte budget.
    EffectsLimit,
    /// A reported draw cannot be reproduced from the pad, or the pad ran out.
    DiceMismatch,
    /// The expression uses a feature v0 does not support (fields, nested rules).
    DiceExpression,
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
            Self::EffectsLimit => "effects_limit",
            Self::DiceMismatch => "dice_mismatch",
            Self::DiceExpression => "dice_expression_invalid",
        }
    }
}
