//! Wire protocol: envelope, Intent/Event/Snapshot, error codes (serde + specta).
//!
//! This crate is the root of the dependency graph and must stay free of I/O, async runtimes and
//! Tauri, so the same types serve the desktop app, the session server and a future web client.
//! See `docs/protocol.md`.

pub mod board;
pub mod effect;
pub mod error;
pub mod event;
pub mod ids;
pub mod intent;
pub mod item;
pub mod library;
pub mod mechanics;
pub mod rules_view;
pub use item::*;
pub use rules_view::*;
pub mod modifier;
pub use modifier::*;
pub mod message;
pub mod model;
pub mod patch;
pub use mechanics::*;
pub mod playlist;
pub mod plugin;
pub mod plugin_store;
pub mod roll;
pub mod sheet_schema;
mod snapshot;
pub mod theme;
pub mod trigger;
pub mod validate;
pub mod versioning;
pub mod zone;

#[cfg(feature = "arbitrary")]
pub mod arbitrary;

pub use board::{
    BoardDto, BoardEdgeDto, BoardLink, BoardNodeContent, BoardNodeDto, BoardVisibility,
    MAX_BOARD_COORD, MAX_BOARD_EDGES, MAX_BOARD_NODES, MAX_NODE_SIZE, MAX_NOTE_LEN, MIN_NODE_SIZE,
};
pub use effect::{
    EffectDuration, MAX_EFFECT_LABEL, MAX_EFFECT_MINUTES, MAX_EFFECT_SPAN, MAX_EFFECTS_PER_TOKEN,
    TokenEffectDto,
};
pub use error::RejectReason;
pub use event::{Event, EventBatch};
pub use ids::{
    AssetId, BoardEdgeId, BoardId, BoardNodeId, CharacterId, ChatMessageId, CombatId, CombatantId,
    EffectId, FogOpId, IntentId, ItemId, JournalEntryId, JournalFolderId, LibraryFolderId, MapId,
    MessageId, PlaylistId, Role, RollRequestId, Seq, SessionId, TokenId, TriggerId, UserId,
    Version, ZoneId, uuid_v7_from_random,
};
pub use intent::{Intent, IntentEnvelope, IntentOutcome, PayloadHash, VersionPolicy};
pub use library::{
    Library, LibraryFolderDto, MAX_LIBRARY_FOLDERS, MAX_LOOPING_SOUNDS, MAX_SOUND_POSITION_MS,
    MAX_VOLUME, SoundDto,
};
pub use message::{Acceptance, ClientMessage, Envelope, Rejection, ServerMessage};
pub use model::{
    AssetDto, AssetTileDto, AssetUsage, CHAT_SNAPSHOT_LEN, CampaignMeta, CharacterDto,
    CharacterKind, CharacterStatus, ChatKind, ChatMessageDto, ChatVisibility, CombatDto,
    CombatantDto, DiceRollDto, DiceTermDto, DieDto, FieldVisibility, FogDto, FogOp, FogOpKind,
    FogShape, GameClock, Grid, GridKind, JournalEntryDto, JournalEntryMeta, JournalFolderDto,
    JournalVisibility, MAX_CHAT_LEN, MAX_CONDITIONS, MAX_JOURNAL_BYTES, MAX_SHEET_BYTES, MapDto,
    RollStatisticsDto, SystemMessage, TokenDisposition, TokenDto, TokenField, TokenInspectorPolicy,
    TokenInspectorView, TokenLayer, UserDto, VisibilityPolicy,
};
pub use model::{
    JournalEntryKind, JournalTable, MAX_CELL_LEN, MAX_COLUMN_WIDTH, MAX_TABLE_COLUMNS,
    MAX_TABLE_ROWS, MIN_COLUMN_WIDTH, TableColumn,
};
pub use model::{
    MAX_BRUSH_POINTS, MAX_BRUSH_RADIUS, MAX_CELL_SIZE, MAX_COMBATANTS, MAX_FOG_OPS, MAX_FOG_POINTS,
    MAX_FOLDER_DEPTH, MAX_MAP_SIZE, MIN_CELL_SIZE, UNITS16_PER_UNIT,
};
pub use playlist::{MAX_PLAYLIST_TRACKS, MAX_PLAYLISTS, PlaylistDto, PlaylistTrackDto};
pub use plugin::{
    ConditionDef, InventoryDef, Label, LocalizedText, MAX_PLUGIN_BYTES, MAX_TRIGGER_TEMPLATES,
    PluginDto, PluginFeatureDef, PluginKind, ResourceDef, RollDef, SystemRulesDto, TemplateParam,
    TemplateParamKind, TriggerTemplateDto,
};
pub use roll::{
    MAX_ROLL_REQUESTS, MAX_ROLL_TARGETS, RollCheckResult, RollRequestDto, RollRequestStatus,
};
pub use snapshot::Snapshot;
pub use theme::{THEME_COLOR_VARIABLES, ThemeDto, validate_theme};
pub use trigger::{
    AttackCheck, EffectDurationDef, MAX_SPAWN_TOKENS, MAX_TRIGGER_STEPS, MAX_TRIGGER_TEXT,
    MAX_TRIGGERS, MAX_TRIGGERS_PER_INTENT, ResourceTarget, RevealTarget, SpawnPlacement,
    TriggerAction, TriggerDef, TriggerDto, TriggerEvent, TriggerFiredDto, TriggerStep,
};
/// Re-exported so dependants use the exact same UUID type.
pub use uuid::Uuid;
pub use validate::{
    MAX_SAFE_INTEGER, SheetFieldError, is_js_safe, is_uuid_v7, sheet_field, validate_sheet_json,
};
pub use versioning::{
    PlanStep, PlanWarning, RemoveGuard, SchemaVersion, UpcastError, UpcastOutcome, UpcastPlan,
    UpcastRegistry, UpcastRequest, UpcastRule, VersionKind, upcast,
};
pub use zone::{
    MAX_ZONE_PARTS, MAX_ZONE_POINTS, MAX_ZONES_PER_MAP, ZoneDto, ZoneLabel, ZoneOcclusion,
    ZoneShape,
};

/// Protocol version. Peers with a different version are refused with
/// [`RejectReason::ProtocolMismatch`].
// 24: the dice audit of a plugin run (ADR-0079). 23 was the merge of the two lines
// (void/scene/plugin-store facts and image presentation); both are prerequisites, so the
// merged build could not use either number.
pub const PROTOCOL_VERSION: u32 = 24;

/// Registers every protocol type that is exported to TypeScript.
#[cfg(feature = "specta")]
#[must_use]
pub fn register_types(types: specta::Types) -> specta::Types {
    types
        .register::<ClientMessage>()
        .register::<ServerMessage>()
        .register::<IntentOutcome>()
        .register::<Role>()
        .register::<RollStatisticsDto>()
}
