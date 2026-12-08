//! Store/journal wire facts and their explicit protocol limits.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Committed keys for one package content hash.
pub type PluginStoreRows = std::collections::BTreeMap<String, Value>;
/// Authoritative store grouped by package content hash; absent namespaces have no rows.
pub type PluginStoreState = std::collections::BTreeMap<String, PluginStoreRows>;

/// Longest store key, in bytes.
pub const MAX_PLUGIN_KEY_BYTES: usize = 128;

/// Most segments (`a.b.c`) a key may have.
pub const MAX_PLUGIN_KEY_SEGMENTS: usize = 8;

/// Largest one value, in bytes of canonical JSON.
pub const MAX_PLUGIN_VALUE_BYTES: usize = 64 * 1024;

/// Deepest nesting accepted inside a value.
pub const MAX_PLUGIN_VALUE_DEPTH: u32 = 8;

/// Most keys one plugin may hold inside one campaign.
pub const MAX_PLUGIN_KEYS: usize = 1024;

/// Most bytes one plugin may hold inside one campaign.
pub const MAX_PLUGIN_BYTES: usize = 1024 * 1024;

/// Most dice draws one invocation may report (ADR-0079).
pub const MAX_PLUGIN_DICE_DRAWS: usize = 256;

/// Longest dice expression accepted in one audited draw, in UTF-8 bytes.
pub const MAX_PLUGIN_DICE_EXPRESSION_BYTES: usize = 256;

/// Largest entropy pad one audited draw may address, in bytes.
pub const MAX_PLUGIN_DICE_ENTROPY_BYTES: usize = 256;

/// Largest canonical JSON of one full audited draw, in bytes.
pub const MAX_PLUGIN_DICE_ROLL_BYTES: usize = 8 * 1024;

/// One audited roll, exactly as the guest asked for it and as it came out.
///
/// The offset and byte count make the draw reproducible against the entropy the host handed over
/// (ADR-0074); `roll` is the same wire shape a chat roll uses.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PluginDiceDraw {
    /// Expression exactly as the guest passed it.
    pub expression: String,
    /// Byte offset in the entropy pad where this draw started.
    pub offset: u32,
    /// Pad bytes this draw consumed; rejection sampling makes it data-dependent.
    pub bytes: u32,
    /// Evaluated roll.
    pub roll: crate::DiceRollDto,
}

/// Longest journal label, in bytes.
pub const MAX_PLUGIN_JOURNAL_KIND_BYTES: usize = 64;

/// Largest one journal payload, in bytes of canonical JSON.
pub const MAX_PLUGIN_JOURNAL_PAYLOAD_BYTES: usize = 16 * 1024;

/// Most journal records one batch may carry.
pub const MAX_PLUGIN_JOURNAL_RECORDS: usize = 256;

/// Most store changes in one committed batch (a full 1024-key replacement needs 2048).
pub const MAX_PLUGIN_CHANGES: usize = 2048;
/// Logical content bytes across all plugin channels/namespaces in an event batch.
/// Counts canonical values/payloads plus UTF-8 keys/kinds, excluding event envelope bytes.
pub const MAX_PLUGIN_BATCH_BYTES: usize = 2 * 1024 * 1024;

/// Why a plugin batch was refused. Codes are stable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginStoreError {
    /// The key is empty, too long, has too many segments or uses a forbidden character.
    KeyInvalid,
    /// The canonical value exceeds its byte limit or cannot be encoded.
    ValueInvalid,
    /// The batch would leave the plugin over its key count.
    QuotaKeys,
    /// The batch would leave the plugin over its byte total.
    QuotaBytes,
    /// The journal label is empty, too long or outside `[a-z0-9._-]`.
    JournalKind,
    /// The journal payload is not JSON or too large.
    JournalPayload,
    /// Too many journal records in one batch.
    JournalCount,
    /// A number is outside the range JavaScript represents exactly (ADR-0016).
    NotJsSafe,
    /// A namespace is not a lowercase archive SHA-256.
    Namespace,
    /// A value exceeds the nesting limit.
    ValueTooDeep,
    /// Only JSON integers, not floats, cross this boundary.
    NotJson,
    /// Changes must have strictly increasing, unique keys.
    NonCanonicalChanges,
    /// Store changes exceed the per-batch count.
    BatchCount,
    /// Logical content exceeds the per-batch budget.
    BatchBytes,
    /// More audited dice draws than one batch may carry.
    DiceCount,
    /// A dice expression, byte cursor or byte count is malformed or out of range.
    DiceInvalid,
}

impl PluginStoreError {
    /// Stable machine-readable code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::KeyInvalid => "key_invalid",
            Self::ValueInvalid => "value_too_large",
            Self::QuotaKeys => "quota_keys",
            Self::QuotaBytes => "quota_bytes",
            Self::JournalKind => "journal_type_invalid",
            Self::JournalPayload => "journal_payload_invalid",
            Self::JournalCount => "journal_count_invalid",
            Self::NotJsSafe => "not_js_safe",
            Self::Namespace => "plugin_namespace_invalid",
            Self::ValueTooDeep => "value_too_deep",
            Self::NotJson => "not_json",
            Self::NonCanonicalChanges => "noncanonical_changes",
            Self::BatchCount => "plugin_batch_count",
            Self::BatchBytes => "plugin_batch_bytes",
            Self::DiceCount => "plugin_dice_count",
            Self::DiceInvalid => "plugin_dice_invalid",
        }
    }
}

/// One staged store change: a value to write, or a deletion.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum PluginStoreChange {
    /// Writes `value` under `key`. A JSON null here is a stored null.
    Set {
        /// Store key.
        key: String,
        /// Value to store; may be an explicit JSON null.
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Unknown))]
        value: Value,
    },
    /// Removes `key`.
    Delete {
        /// Store key.
        key: String,
    },
}

impl PluginStoreChange {
    /// The key this change touches.
    #[must_use]
    pub fn key(&self) -> &str {
        match self {
            Self::Set { key, .. } | Self::Delete { key } => key,
        }
    }
}

/// One journal record a plugin asked for.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PluginJournalRecord {
    /// Local label, `[a-z0-9][a-z0-9._-]*`. Not an event type and not an envelope.
    pub kind: String,
    /// Opaque payload, bounded by [`MAX_PLUGIN_JOURNAL_PAYLOAD_BYTES`].
    #[cfg_attr(feature = "specta", specta(type = specta_typescript::Unknown))]
    pub payload: Value,
}
