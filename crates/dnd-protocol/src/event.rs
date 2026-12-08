//! Events: facts produced by `dnd-game-core`. Clients and the database projection apply them.
//!
//! Create/update events carry the full resulting entity so that applying them is idempotent and
//! needs no knowledge of the previous state.

use serde::{Deserialize, Serialize};

use crate::board::{BoardDto, BoardEdgeDto, BoardNodeDto};
use crate::effect::TokenEffectDto;
use crate::ids::{
    AssetId, BoardEdgeId, BoardId, BoardNodeId, CombatId, CombatantId, EffectId, IntentId,
    JournalEntryId, JournalFolderId, LibraryFolderId, MapId, Seq, TokenId, TriggerId, ZoneId,
};
use crate::library::{LibraryFolderDto, SoundDto};
use crate::model::{
    AssetDto, CampaignMeta, CharacterDto, ChatMessageDto, CombatDto, CombatantDto, FogOp,
    JournalEntryDto, JournalFolderDto, MapDto, TokenDto, UserDto,
};
use crate::plugin::PluginDto;
use crate::roll::RollRequestDto;
use crate::trigger::{TriggerDto, TriggerFiredDto};
use crate::zone::ZoneDto;

/// A fact about a state change.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Event {
    ImagePresentationChanged {
        presentation: Option<crate::model::PresentedImageDto>,
    },
    RulesViewUpdated {
        view: crate::RulesView,
    },
    ItemCreated {
        item: crate::ItemDto,
    },
    ItemUpdated {
        item: crate::ItemDto,
    },
    ItemDeleted {
        id: crate::ItemId,
    },
    GameTimeAdvanced {
        clock: crate::GameClock,
    },
    PluginRuntimeUpdated {
        runtime: Box<crate::PluginRuntime>,
    },
    CampaignMetaUpdated {
        campaign: CampaignMeta,
    },

    MapCreated {
        map: MapDto,
    },
    MapUpdated {
        map: MapDto,
    },
    MapDeleted {
        id: MapId,
    },
    /// Appended to the map's fog; applying the same `op.id` twice adds it once.
    FogApplied {
        map_id: MapId,
        op: FogOp,
    },
    /// The map's fog now has no operations, only the initial state.
    FogReset {
        map_id: MapId,
        covered: bool,
    },

    TokenCreated {
        token: TokenDto,
    },
    TokenUpdated {
        token: TokenDto,
    },
    TokenMoved {
        id: TokenId,
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        x: i64,
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        y: i64,
    },
    TokenDeleted {
        id: TokenId,
    },

    CharacterCreated {
        character: CharacterDto,
    },
    /// Any change: name, sheet, status, owner.
    CharacterDeleted {
        id: crate::CharacterId,
    },
    CharacterUpdated {
        character: CharacterDto,
    },

    JournalEntryCreated {
        entry: JournalEntryDto,
    },
    /// Any change: text, title, folder, order, visibility.
    JournalEntryUpdated {
        entry: JournalEntryDto,
    },
    JournalEntryDeleted {
        id: JournalEntryId,
    },
    JournalFolderCreated {
        folder: JournalFolderDto,
    },
    /// Renamed or moved.
    JournalFolderUpdated {
        folder: JournalFolderDto,
    },
    /// The folder only: deleting a folder also sends the deletion of everything in it, entries
    /// and subfolders first.
    JournalFolderDeleted {
        id: JournalFolderId,
    },

    AssetRegistered {
        asset: Box<AssetDto>,
    },

    CombatStarted {
        combat: CombatDto,
    },
    /// Round or turn changed.
    CombatUpdated {
        combat: CombatDto,
    },
    /// The combat and all its combatants are gone.
    CombatEnded {
        id: CombatId,
    },
    CombatantAdded {
        combatant: CombatantDto,
    },
    /// Initiative changed.
    CombatantUpdated {
        combatant: CombatantDto,
    },
    CombatantRemoved {
        id: CombatantId,
    },

    /// A text, roll or system message.
    ChatMessagePosted {
        message: ChatMessageDto,
    },

    /// A participant of a session became (or already is) a user of the campaign. Produced by the
    /// session server when someone joins, not by an intent (ADR-0022).
    UserJoined {
        user: UserDto,
    },

    /// A plugin is installed (or replaced) in the campaign (ADR-0023).
    PluginInstalled {
        plugin: Box<PluginDto>,
    },
    PluginUninstalled {
        id: String,
    },
    /// The campaign's rules changed.
    SystemPluginSet {
        id: Option<String>,
    },

    /// A board appeared (ADR-0024).
    BoardCreated {
        board: BoardDto,
    },
    /// Renamed, shown to or hidden from players.
    BoardUpdated {
        board: BoardDto,
    },
    /// Its nodes and edges were deleted by earlier events of the batch.
    BoardDeleted {
        id: BoardId,
    },
    BoardNodeCreated {
        node: BoardNodeDto,
    },
    BoardNodeUpdated {
        node: BoardNodeDto,
    },
    /// Last-write-wins position; does not bump the version.
    BoardNodeMoved {
        id: BoardNodeId,
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        x: i64,
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        y: i64,
    },
    /// Its edges were deleted by earlier events of the batch.
    BoardNodeDeleted {
        id: BoardNodeId,
    },
    BoardEdgeCreated {
        edge: BoardEdgeDto,
    },
    BoardEdgeUpdated {
        edge: BoardEdgeDto,
    },
    BoardEdgeDeleted {
        id: BoardEdgeId,
    },

    /// A zone on a map (ADR-0024); GM roles only.
    ZoneCreated {
        zone: ZoneDto,
    },
    ZoneUpdated {
        zone: ZoneDto,
    },
    ZoneDeleted {
        id: ZoneId,
    },

    /// A trigger (ADR-0024); GM roles only.
    TriggerCreated {
        trigger: TriggerDto,
    },
    /// Edited, or a `once` trigger fired.
    TriggerUpdated {
        trigger: TriggerDto,
    },
    TriggerDeleted {
        id: TriggerId,
    },
    /// A trigger fired; its effects follow as ordinary events. GM roles only.
    TriggerFired {
        fired: TriggerFiredDto,
    },

    /// A temporary effect appeared on a token (ADR-0024).
    TokenEffectApplied {
        effect: TokenEffectDto,
    },
    /// Its countdown ticked.
    TokenEffectUpdated {
        effect: TokenEffectDto,
    },
    /// The GM removed it (`expired: false`) or its time came (`expired: true`).
    TokenEffectRemoved {
        id: EffectId,
        expired: bool,
    },

    /// A trigger's manual roll step asked `request.character`'s controller for a roll.
    RollRequested {
        request: RollRequestDto,
    },
    /// Fulfilled (rolled and applied) or cancelled by a GM role.
    RollRequestUpdated {
        request: RollRequestDto,
    },

    /// Library folders (ADR-0026). GM roles only.
    LibraryFolderCreated {
        folder: LibraryFolderDto,
    },
    LibraryFolderUpdated {
        folder: LibraryFolderDto,
    },
    LibraryFolderDeleted {
        id: LibraryFolderId,
    },
    /// An asset was moved to another folder or renamed.
    AssetUpdated {
        asset: Box<AssetDto>,
    },
    /// Replaces shared playback; looping or paused sounds stay in `sounds` (ADR-0028).
    SoundPlayed {
        sound: SoundDto,
    },
    /// A sound stops; `None`: every sound stops.
    SoundStopped {
        asset_id: Option<AssetId>,
    },
    PlaylistCreated {
        playlist: crate::PlaylistDto,
    },
    PlaylistUpdated {
        playlist: crate::PlaylistDto,
    },
    PlaylistDeleted {
        id: crate::PlaylistId,
    },

    /// A committed batch was undone (ADR-0073). The range stays in the journal, so history keeps
    /// the fact; readers derive the voided set from these events and leave the range out of replay.
    EventVoided {
        /// First sequence number of the undone batch.
        target_seq: Seq,
        /// Last sequence number of the undone batch.
        last_seq: Seq,
        /// Why it was undone, as the actor wrote it.
        reason: String,
        /// Whether the actor crossed a scene boundary to do it.
        retroactive: bool,
        /// Who undid it.
        by: crate::UserId,
    },
    /// A scene boundary (ADR-0065): the window for a plain undo opens here, and this event itself
    /// is never undoable.
    SceneEnded {
        /// Who closed the scene.
        by: crate::UserId,
    },

    /// A plugin's staged store writes, committed as one fact (ADR-0075).
    ///
    /// The changes arrive in key order, so equal effects produce equal events. Deletion is a
    /// `delete` kind inside the change, never a `null` value.
    PluginStoreChanged {
        /// Content hash of the package that produced them; also the store namespace.
        plugin_sha256: String,
        /// Changes in key order.
        changes: Vec<crate::plugin_store::PluginStoreChange>,
    },
    /// A plugin's staged journal records, committed as one fact (ADR-0075).
    ///
    /// A record is a namespaced request, not an authoritative event: the namespace is the package
    /// content hash and the label is local, so a plugin cannot forge a core event type.
    PluginJournalRecorded {
        /// Content hash of the package that produced them.
        plugin_sha256: String,
        /// Records in call order.
        records: Vec<crate::plugin_store::PluginJournalRecord>,
    },

    /// A guest rolled dice under host entropy; the audit is the fact itself (ADR-0079).
    ///
    /// Recorded once per invocation in the same batch as its other facts, so a retry after a
    /// restart returns the stored outcome instead of rolling again. Applying it changes no state:
    /// the journal is the record.
    PluginDiceRolled {
        /// Content hash of the package that rolled.
        plugin_sha256: String,
        /// Rolls in call order.
        draws: Vec<crate::plugin_store::PluginDiceDraw>,
    },

    /// Stands in for an event the recipient may not see, so sequence numbers stay contiguous
    /// (ADR-0022). Never stored; applying it changes nothing.
    Redacted,
}

/// Events produced by one accepted intent. Event `i` of the batch has sequence number `seq + i`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct EventBatch {
    /// Sequence number of the first event in `events`.
    pub seq: Seq,
    /// The intent that caused these events, if any.
    pub caused_by: Option<IntentId>,
    pub events: Vec<Event>,
}

impl EventBatch {
    /// Sequence number of the last event, or `seq - 1` for an empty batch.
    #[must_use]
    pub fn last_seq(&self) -> Seq {
        let len = i64::try_from(self.events.len()).unwrap_or(i64::MAX);
        Seq(self.seq.0.saturating_add(len).saturating_sub(1))
    }
}
