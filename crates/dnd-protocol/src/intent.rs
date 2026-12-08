//! Intents: requests to change the game state. Only `dnd-game-core` decides whether they apply.

use serde::{Deserialize, Serialize};

use crate::ids::Seq;

use crate::board::{BoardNodeContent, BoardVisibility};
use crate::ids::{
    AssetId, BoardEdgeId, BoardId, BoardNodeId, CharacterId, ChatMessageId, CombatId, CombatantId,
    IntentId, JournalEntryId, JournalFolderId, LibraryFolderId, MapId, RollRequestId, TokenId,
    TriggerId, UserId, Version, ZoneId,
};
use crate::library::Library;
use crate::model::{
    AssetDto, CharacterKind, FogOp, Grid, JournalTable, JournalVisibility, TokenDisposition,
    TokenLayer,
};
use crate::plugin::PluginDto;
use crate::trigger::TriggerDef;
use crate::zone::{ZoneLabel, ZoneShape};

/// An intent together with its correlation id and the version it was based on (ADR-0003).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct IntentEnvelope {
    pub intent_id: IntentId,
    /// Required for intents that modify or delete an existing entity, except `move_token`
    /// (last-write-wins). Ignored for creations.
    pub expected_version: Option<Version>,
    /// Unix ms when the sender created it; servers overwrite it on receipt. The core has no
    /// clock of its own: this input sets the deadlines of real-time token effects (ADR-0024).
    /// Outside the payload hash, so a repeat with a fresh timestamp stays the same intent.
    #[serde(default)]
    #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
    pub ts_ms: i64,
    pub intent: Intent,
}

/// A request to change state. Update intents carry only the fields to change (`null` = keep).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Intent {
    /// GM / Co-GM: present one image to the table, last-write-wins.
    ShowImage {
        asset_id: AssetId,
    },
    /// GM / Co-GM: close this presentation for everyone, checked against the active show.
    HideImage {
        id: IntentId,
    },
    ResolveActionSave {
        group: IntentId,
        target: TokenId,
    },
    CancelActionSaves {
        group: IntentId,
    },
    AdvanceCalendarTime {
        amount: u16,
        unit: crate::CalendarUnit,
    },
    CreateItem {
        id: crate::ItemId,
        /// An object or a skill; missing in old intents: an item. Named `item_kind` because the
        /// intent itself is tagged by `kind`.
        #[serde(default)]
        item_kind: crate::ItemKind,
        name: String,
        /// Plugin item type; `None` creates a free-form item (ADR-0062).
        #[serde(default)]
        type_id: Option<String>,
        #[serde(default)]
        description: String,
        sheet_json: Option<String>,
        visible_to_players: bool,
    },
    InstantiateItem {
        id: crate::ItemId,
        template: crate::ItemId,
        owner: Option<CharacterId>,
    },
    UpdateItem {
        id: crate::ItemId,
        name: Option<String>,
        #[serde(default)]
        description: Option<String>,
        sheet_json: Option<String>,
        visible_to_players: Option<bool>,
        /// Campaign state id; `Some("")` clears it back to the campaign default (ADR-0062).
        #[serde(default)]
        state: Option<String>,
        /// Replaces the whole list; `Some(vec![])` removes every adjustment.
        #[serde(default)]
        effects: Option<Vec<crate::ItemEffect>>,
        #[serde(default)]
        grants: Option<Vec<String>>,
        /// Replaces the whole list; `Some(vec![])` removes every custom value.
        #[serde(default)]
        values: Option<Vec<crate::ItemValue>>,
    },
    /// Copies an item under a new id: the GM's "duplicate" (ADR-0062).
    DuplicateItem {
        id: crate::ItemId,
        new_id: crate::ItemId,
    },
    TransferItem {
        id: crate::ItemId,
        owner: Option<CharacterId>,
    },
    DeleteItem {
        id: crate::ItemId,
    },
    /// GM/Co-GM: advance fictional time by 1..=604800 seconds, checked clock version.
    AdvanceGameTime {
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        seconds: i64,
    },
    UpdateCampaignMeta {
        name: Option<String>,
        description: Option<String>,
        /// Replaces the campaign's token inspector policy (ADR-0061).
        #[serde(default)]
        token_inspector: Option<crate::model::TokenInspectorPolicy>,
        /// Replaces the campaign's item states; an empty list restores the built-in ones
        /// (ADR-0062).
        #[serde(default)]
        item_states: Option<Vec<crate::ItemStateDef>>,
        /// Replaces what players may read of characters and tokens (ADR-0063).
        #[serde(default)]
        visibility: Option<crate::VisibilityPolicy>,
    },

    CreateMap {
        id: MapId,
        name: String,
        /// Free text for the inspector; may be empty.
        #[serde(default)]
        description: String,
        background_asset_id: Option<AssetId>,
        /// Logical size (ADR-0016), `1..=MAX_MAP_SIZE`; fixed for the life of the map.
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        width: i64,
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        height: i64,
        grid: Grid,
        visible_to_players: bool,
    },
    UpdateMap {
        id: MapId,
        name: Option<String>,
        description: Option<String>,
        grid: Option<Grid>,
        visible_to_players: Option<bool>,
    },
    DeleteMap {
        id: MapId,
    },
    /// GM / Co-GM. Appends a reveal/hide operation to the map's fog (ADR-0019). The shape must
    /// lie on the map; `op.id` is a new UUIDv7. Does not change the map version.
    ApplyFog {
        map_id: MapId,
        op: FogOp,
    },
    /// GM / Co-GM. Drops every fog operation: the whole map becomes covered or clear.
    ResetFog {
        map_id: MapId,
        covered: bool,
    },

    /// GM / Co-GM. Opens a combat on a map (one per map), round 1, nobody's turn yet (ADR-0020).
    StartCombat {
        id: CombatId,
        map_id: MapId,
    },
    /// GM / Co-GM. A token of the combat's map (each at most once) and/or a character.
    AddCombatant {
        id: CombatantId,
        combat_id: CombatId,
        token_id: Option<TokenId>,
        character_id: Option<CharacterId>,
        name: String,
    },
    /// GM / Co-GM. If it was their turn, the turn passes to the next combatant.
    RemoveCombatant {
        id: CombatantId,
    },
    /// GM / Co-GM, or the owner of the combatant's character. Rolls the initiative formula
    /// against the character's sheet; the roll is posted to chat.
    RollInitiative {
        id: CombatantId,
    },
    /// GM / Co-GM. Sets (or clears) a combatant's initiative by hand.
    SetInitiative {
        id: CombatantId,
        #[cfg_attr(feature = "specta", specta(type = Option<specta_typescript::Number>))]
        initiative: Option<i64>,
    },
    /// GM / Co-GM, or the owner of the character whose turn it is. Passes the turn in initiative
    /// order; after the last combatant a new round starts.
    NextTurn {
        combat_id: CombatId,
    },
    /// GM / Co-GM. Removes the combat with its combatants.
    EndCombat {
        id: CombatId,
    },

    CreateToken {
        id: TokenId,
        map_id: MapId,
        character_id: Option<CharacterId>,
        asset_id: Option<AssetId>,
        name: String,
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        x: i64,
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        y: i64,
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        rotation: f64,
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        scale: f64,
        layer: TokenLayer,
        visible: bool,
        /// Whose side the token is on; absent in stored offline ops: neutral.
        #[serde(default)]
        disposition: TokenDisposition,
    },
    UpdateToken {
        id: TokenId,
        name: Option<String>,
        #[cfg_attr(feature = "specta", specta(type = Option<specta_typescript::Number>))]
        rotation: Option<f64>,
        #[cfg_attr(feature = "specta", specta(type = Option<specta_typescript::Number>))]
        scale: Option<f64>,
        layer: Option<TokenLayer>,
        visible: Option<bool>,
        disposition: Option<TokenDisposition>,
        /// Replaces the token's inspector override (ADR-0061). An empty policy — no reveal and no
        /// conceal — clears the override, so the token follows the campaign again.
        #[serde(default)]
        inspector: Option<crate::model::TokenInspectorPolicy>,
    },
    /// Last-write-wins: no version check, does not bump the token version (ADR-0003).
    MoveToken {
        id: TokenId,
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        x: i64,
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        y: i64,
    },
    DeleteToken {
        id: TokenId,
    },

    /// Players create their own `pc` in `draft` (owner = themselves); GM / Co-GM create any
    /// character directly as `active`.
    CreateCharacter {
        id: CharacterId,
        character_kind: CharacterKind,
        name: String,
        owner: Option<UserId>,
        sheet_json: String,
    },
    /// GM / Co-GM: permanently delete a character; linked tokens and initiative entries remain unlinked.
    DeleteCharacter {
        id: CharacterId,
    },
    UpdateCharacter {
        id: CharacterId,
        name: Option<String>,
        sheet_json: Option<String>,
    },
    /// draft → pending_approval (owner or GM).
    SubmitCharacter {
        id: CharacterId,
    },
    /// pending_approval → active (GM / Co-GM).
    ApproveCharacter {
        id: CharacterId,
    },
    /// pending_approval → draft, back to the player for changes (GM / Co-GM).
    ReturnCharacter {
        id: CharacterId,
    },
    /// any → archived (GM / Co-GM).
    ArchiveCharacter {
        id: CharacterId,
    },
    /// GM / Co-GM; `owner` must be a known user.
    AssignCharacterOwner {
        id: CharacterId,
        owner: Option<UserId>,
    },

    /// GM / Co-GM. Placed last in its folder. With `table` it is a table entry (ADR-0026) and
    /// `markdown` must be empty; an entry stays a text or a table for good.
    CreateJournalEntry {
        id: JournalEntryId,
        folder_id: Option<JournalFolderId>,
        title: String,
        markdown: String,
        visibility: JournalVisibility,
        players_can_edit: bool,
        #[serde(default)]
        table: Option<JournalTable>,
    },
    /// GM / Co-GM change anything; players only `title`/`markdown`/`table` of entries that are
    /// visible to them and marked `players_can_edit`.
    UpdateJournalEntry {
        id: JournalEntryId,
        title: Option<String>,
        markdown: Option<String>,
        visibility: Option<JournalVisibility>,
        players_can_edit: Option<bool>,
        /// The whole table of a table entry (like `markdown` of a text).
        #[serde(default)]
        table: Option<JournalTable>,
    },
    /// GM / Co-GM: move into `folder_id` (`None`: the root) at position `sort_order`.
    MoveJournalEntry {
        id: JournalEntryId,
        folder_id: Option<JournalFolderId>,
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        sort_order: i64,
    },
    /// GM / Co-GM.
    DeleteJournalEntry {
        id: JournalEntryId,
    },
    /// GM / Co-GM. A folder in `parent` (`None`: the root), last among its siblings. Sibling folders
    /// have different names (ADR-0021).
    CreateJournalFolder {
        id: JournalFolderId,
        parent: Option<JournalFolderId>,
        name: String,
    },
    /// GM / Co-GM.
    RenameJournalFolder {
        id: JournalFolderId,
        name: String,
    },
    /// GM / Co-GM: into `parent` at `sort_order`; never into itself or its own subfolders.
    MoveJournalFolder {
        id: JournalFolderId,
        parent: Option<JournalFolderId>,
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        sort_order: i64,
    },
    /// GM / Co-GM. Deletes the folder with all its subfolders and entries.
    DeleteJournalFolder {
        id: JournalFolderId,
    },

    /// GM / Co-GM. Records an image the server-side import already validated, converted and
    /// stored; the same original (`sha256`) cannot be registered twice.
    RegisterAsset {
        /// Boxed: by far the largest intent payload (keeps `Intent` small).
        asset: Box<AssetDto>,
    },

    /// Everyone except spectators.
    SendMessage {
        id: ChatMessageId,
        body: String,
    },
    /// Everyone except spectators. `hidden` (seen by GM roles only) is for GM and Co-GM. Field
    /// references (`@str_mod`) read the sheet of `character_id`, which a player must own.
    RollDice {
        id: ChatMessageId,
        expression: String,
        hidden: bool,
        character_id: Option<CharacterId>,
        /// A roll of the system (a sheet button): the core rolls the system's formula, and
        /// triggers know which roll it was (ADR-0024).
        roll: Option<String>,
    },
    /// The character's conditions (ids of the system's), replacing the current ones. GM roles,
    /// or the owner of an active or draft character.
    SetConditions {
        id: CharacterId,
        conditions: Vec<String>,
    },
    /// GM / Co-GM: adds an item to the character's inventory list (the system's `inventory`).
    GiveItem {
        id: CharacterId,
        name: String,
    },

    /// GM / Co-GM: installs (or replaces) a plugin in the campaign (ADR-0023). The client reads
    /// the package; the core checks the rules again.
    InstallPlugin {
        plugin: Box<PluginDto>,
    },
    /// GM / Co-GM. The campaign's system plugin cannot be uninstalled.
    MoveTokenWithMode {
        id: TokenId,
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        x: i64,
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        y: i64,
        mode: crate::MovementMode,
    },
    ResolvePluginReaction {
        movement: crate::IntentId,
        source: TokenId,
        accept: bool,
    },
    CancelPluginMovement {
        movement: crate::IntentId,
    },
    ResolveActionReaction {
        stack: IntentId,
        frame: IntentId,
        source: TokenId,
        accept: bool,
    },
    ContinuePluginAction {
        stack: IntentId,
        frame: IntentId,
    },
    CancelActionStack {
        stack: IntentId,
    },
    EndMaintainedEffect {
        id: crate::EffectId,
    },
    ExecutePluginAction {
        source: TokenId,
        action: String,
        target: Option<TokenId>,
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        x: i64,
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        y: i64,
    },
    ConfigurePluginFeature {
        id: String,
        feature: String,
        enabled: bool,
    },
    UninstallPlugin {
        id: String,
    },
    /// GM / Co-GM: the campaign's rules (`None`: no system, free-form sheets).
    SetSystemPlugin {
        id: Option<String>,
    },

    /// GM / Co-GM: a new board (ADR-0024), hidden from players until shown.
    CreateBoard {
        id: BoardId,
        name: String,
    },
    UpdateBoard {
        id: BoardId,
        name: Option<String>,
        visible_to_players: Option<bool>,
    },
    /// Deletes the board with its nodes and edges.
    DeleteBoard {
        id: BoardId,
    },
    CreateBoardNode {
        id: BoardNodeId,
        board_id: BoardId,
        content: BoardNodeContent,
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        x: i64,
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        y: i64,
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        width: i64,
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        height: i64,
        visibility: BoardVisibility,
    },
    UpdateBoardNode {
        id: BoardNodeId,
        content: Option<BoardNodeContent>,
        #[cfg_attr(feature = "specta", specta(type = Option<specta_typescript::Number>))]
        width: Option<i64>,
        #[cfg_attr(feature = "specta", specta(type = Option<specta_typescript::Number>))]
        height: Option<i64>,
        visibility: Option<BoardVisibility>,
    },
    /// Last-write-wins, like a token move (ADR-0003).
    MoveBoardNode {
        id: BoardNodeId,
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        x: i64,
        #[cfg_attr(feature = "specta", specta(type = specta_typescript::Number))]
        y: i64,
    },
    /// Deletes the node with its edges.
    DeleteBoardNode {
        id: BoardNodeId,
    },
    CreateBoardEdge {
        id: BoardEdgeId,
        board_id: BoardId,
        from: BoardNodeId,
        to: BoardNodeId,
        label: String,
        directed: bool,
        visibility: BoardVisibility,
    },
    UpdateBoardEdge {
        id: BoardEdgeId,
        label: Option<String>,
        directed: Option<bool>,
        visibility: Option<BoardVisibility>,
    },
    DeleteBoardEdge {
        id: BoardEdgeId,
    },

    /// GM / Co-GM: a named area on a map for triggers (ADR-0024).
    CreateZone {
        id: ZoneId,
        map_id: MapId,
        name: String,
        shape: ZoneShape,
    },
    UpdateZone {
        id: ZoneId,
        name: Option<String>,
        shape: Option<ZoneShape>,
        /// Moves the zone's name: the top-left corner of the text, on the map.
        #[serde(default)]
        label: Option<ZoneLabel>,
    },
    /// GM/Co-GM: physical blockers on a zone, checked version.
    SetZoneOcclusion {
        id: ZoneId,
        occlusion: crate::ZoneOcclusion,
    },
    /// Changes RGB color (GM/Co-GM, checked version).
    SetZoneColor {
        id: ZoneId,
        color: u32,
    },
    DeleteZone {
        id: ZoneId,
    },
    /// Joins zones of the same map into `into` (its parts and theirs); the others are deleted and
    /// triggers watching them watch `into` instead.
    MergeZones {
        into: ZoneId,
        from: Vec<ZoneId>,
    },

    /// GM / Co-GM: a trigger (ADR-0024).
    CreateTrigger {
        id: TriggerId,
        definition: TriggerDef,
    },
    /// Replaces the definition; a fired `once` trigger is armed again.
    UpdateTrigger {
        id: TriggerId,
        definition: TriggerDef,
    },
    DeleteTrigger {
        id: TriggerId,
    },
    /// The GM's button: runs a `manual` trigger, for the character of `token` if given.
    FireTrigger {
        id: TriggerId,
        token: Option<TokenId>,
    },
    /// GM / Co-GM: removes a temporary effect from a token (ADR-0024).
    RemoveTokenEffect {
        id: crate::ids::EffectId,
    },

    /// GM / Co-GM (ADR-0026). A folder in `parent` of the same library (`None`: its root).
    CreateLibraryFolder {
        id: LibraryFolderId,
        library: Library,
        parent: Option<LibraryFolderId>,
        name: String,
    },
    /// GM / Co-GM.
    RenameLibraryFolder {
        id: LibraryFolderId,
        name: String,
    },
    /// GM / Co-GM: into `parent` of the same library, never into itself.
    MoveLibraryFolder {
        id: LibraryFolderId,
        parent: Option<LibraryFolderId>,
    },
    /// GM / Co-GM: the folder and its subfolders; their assets go back to the library's root.
    DeleteLibraryFolder {
        id: LibraryFolderId,
    },
    /// GM / Co-GM: into a folder of the asset's library (`None`: its root).
    MoveAsset {
        id: AssetId,
        folder_id: Option<LibraryFolderId>,
    },
    /// GM / Co-GM: the name shown in the library.
    RenameAsset {
        id: AssetId,
        name: String,
    },
    CreatePlaylist {
        id: crate::PlaylistId,
        name: String,
        folder_id: Option<LibraryFolderId>,
        asset_ids: Vec<AssetId>,
    },
    UpdatePlaylist {
        id: crate::PlaylistId,
        name: String,
        tracks: Vec<crate::PlaylistTrackDto>,
    },
    MovePlaylist {
        id: crate::PlaylistId,
        folder_id: Option<LibraryFolderId>,
    },
    DeletePlaylist {
        id: crate::PlaylistId,
    },
    /// GM / Co-GM: ask selected active characters for a plain check, without a trigger.
    RequestRolls {
        id: RollRequestId,
        label: String,
        dice: String,
        characters: Vec<CharacterId>,
    },
    /// The controller rolls; trigger requests can also apply a resource change.
    FulfillRollRequest {
        id: RollRequestId,
    },
    /// GM / Co-GM: dismiss a pending request, or reverse the delta of a rolled one.
    CancelRollRequest {
        id: RollRequestId,
    },
    /// GM / Co-GM: plays an audio asset to everyone.
    PlaySound {
        asset_id: AssetId,
        volume: u8,
        looped: bool,
    },
    /// GM / Co-GM: replaces shared playback, last-write-wins (ADR-0028).
    SetSoundPlayback {
        asset_id: AssetId,
        position_ms: u32,
        paused: bool,
        volume: u8,
        looped: bool,
    },
    /// GM / Co-GM: stops a sound (`None`: all).
    StopSound {
        asset_id: Option<AssetId>,
    },
    /// GM / Co-GM: undo one committed batch (ADR-0073).
    ///
    /// The unit is a batch, not one event: a cascade (`delete_map` → its tokens) is one fact, and
    /// undoing half of it would leave the campaign in a state no rule ever produced.
    VoidBatch {
        /// First sequence number of the batch to undo.
        target_seq: Seq,
        /// Last sequence number of the batch; equal to `target_seq` for a single event.
        last_seq: Seq,
        /// Why the batch is undone, for the audit trail.
        reason: String,
        /// The actor explicitly asked to cross a scene boundary (GM only).
        retroactive: bool,
    },
    /// GM / Co-GM: close the current scene, opening a new undo window (ADR-0065/ADR-0073).
    CloseScene {},

    /// GM / Co-GM: run one entrypoint of an executable plugin (ADR-0075).
    ///
    /// A request, not a source of events: the adapter runs the guest, converts the staged effects
    /// into events, and the authoritative pipeline decides whether to commit them. Calling `apply`
    /// directly never produces plugin events.
    InvokePluginEntrypoint {
        /// Plugin id the run belongs to.
        plugin_id: String,
        /// Entrypoint label from the package (`server`, `client`, a trigger name).
        entrypoint: String,
        /// JSON object handed to the guest as its input.
        input: String,
        /// Content hash the caller expects to run; a mismatch is a refusal, not a silent swap.
        expected_archive_sha256: String,
    },
}

/// What kind of version handling an intent needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VersionPolicy {
    /// Creates a new entity; no version to compare.
    Create,
    /// Modifies or deletes an existing entity; `expected_version` must match.
    Checked,
    /// Last-write-wins (token positions, fog reset); does not bump versions.
    LastWriteWins,
}

impl Intent {
    /// Stable snake_case name, as in the JSON `kind` tag.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::ResolveActionSave { .. } => "resolve_action_save",
            Self::CancelActionSaves { .. } => "cancel_action_saves",
            Self::AdvanceCalendarTime { .. } => "advance_calendar_time",
            Self::CreateItem { .. } => "create_item",
            Self::InstantiateItem { .. } => "instantiate_item",
            Self::UpdateItem { .. } => "update_item",
            Self::TransferItem { .. } => "transfer_item",
            Self::DuplicateItem { .. } => "duplicate_item",
            Self::DeleteItem { .. } => "delete_item",
            Self::UpdateCampaignMeta { .. } => "update_campaign_meta",
            Self::AdvanceGameTime { .. } => "advance_game_time",
            Self::CreateMap { .. } => "create_map",
            Self::UpdateMap { .. } => "update_map",
            Self::DeleteMap { .. } => "delete_map",
            Self::ApplyFog { .. } => "apply_fog",
            Self::ResetFog { .. } => "reset_fog",
            Self::StartCombat { .. } => "start_combat",
            Self::AddCombatant { .. } => "add_combatant",
            Self::RemoveCombatant { .. } => "remove_combatant",
            Self::RollInitiative { .. } => "roll_initiative",
            Self::SetInitiative { .. } => "set_initiative",
            Self::NextTurn { .. } => "next_turn",
            Self::EndCombat { .. } => "end_combat",
            Self::CreateToken { .. } => "create_token",
            Self::UpdateToken { .. } => "update_token",
            Self::MoveToken { .. } => "move_token",
            Self::DeleteToken { .. } => "delete_token",
            Self::CreateCharacter { .. } => "create_character",
            Self::DeleteCharacter { .. } => "delete_character",
            Self::UpdateCharacter { .. } => "update_character",
            Self::SubmitCharacter { .. } => "submit_character",
            Self::ApproveCharacter { .. } => "approve_character",
            Self::ReturnCharacter { .. } => "return_character",
            Self::ArchiveCharacter { .. } => "archive_character",
            Self::AssignCharacterOwner { .. } => "assign_character_owner",
            Self::CreateJournalEntry { .. } => "create_journal_entry",
            Self::UpdateJournalEntry { .. } => "update_journal_entry",
            Self::MoveJournalEntry { .. } => "move_journal_entry",
            Self::DeleteJournalEntry { .. } => "delete_journal_entry",
            Self::CreateJournalFolder { .. } => "create_journal_folder",
            Self::RenameJournalFolder { .. } => "rename_journal_folder",
            Self::MoveJournalFolder { .. } => "move_journal_folder",
            Self::DeleteJournalFolder { .. } => "delete_journal_folder",
            Self::RegisterAsset { .. } => "register_asset",
            Self::SendMessage { .. } => "send_message",
            Self::RollDice { .. } => "roll_dice",
            Self::SetConditions { .. } => "set_conditions",
            Self::GiveItem { .. } => "give_item",
            Self::InstallPlugin { .. } => "install_plugin",
            Self::UninstallPlugin { .. } => "uninstall_plugin",
            Self::SetSystemPlugin { .. } => "set_system_plugin",
            Self::VoidBatch { .. } => "void_batch",
            Self::InvokePluginEntrypoint { .. } => "invoke_plugin_entrypoint",
            Self::CloseScene { .. } => "close_scene",
            Self::ConfigurePluginFeature { .. } => "configure_plugin_feature",
            Self::MoveTokenWithMode { .. } => "move_token_with_mode",
            Self::ResolvePluginReaction { .. } => "resolve_plugin_reaction",
            Self::CancelPluginMovement { .. } => "cancel_plugin_movement",
            Self::ResolveActionReaction { .. } => "resolve_action_reaction",
            Self::ContinuePluginAction { .. } => "continue_plugin_action",
            Self::CancelActionStack { .. } => "cancel_action_stack",
            Self::EndMaintainedEffect { .. } => "end_maintained_effect",
            Self::ExecutePluginAction { .. } => "execute_plugin_action",
            Self::CreateBoard { .. } => "create_board",
            Self::UpdateBoard { .. } => "update_board",
            Self::DeleteBoard { .. } => "delete_board",
            Self::CreateBoardNode { .. } => "create_board_node",
            Self::UpdateBoardNode { .. } => "update_board_node",
            Self::MoveBoardNode { .. } => "move_board_node",
            Self::DeleteBoardNode { .. } => "delete_board_node",
            Self::CreateBoardEdge { .. } => "create_board_edge",
            Self::UpdateBoardEdge { .. } => "update_board_edge",
            Self::DeleteBoardEdge { .. } => "delete_board_edge",
            Self::CreateZone { .. } => "create_zone",
            Self::UpdateZone { .. } => "update_zone",
            Self::SetZoneColor { .. } => "set_zone_color",
            Self::SetZoneOcclusion { .. } => "set_zone_occlusion",
            Self::DeleteZone { .. } => "delete_zone",
            Self::MergeZones { .. } => "merge_zones",
            Self::CreateTrigger { .. } => "create_trigger",
            Self::UpdateTrigger { .. } => "update_trigger",
            Self::DeleteTrigger { .. } => "delete_trigger",
            Self::FireTrigger { .. } => "fire_trigger",
            Self::RemoveTokenEffect { .. } => "remove_token_effect",
            Self::CreateLibraryFolder { .. } => "create_library_folder",
            Self::RenameLibraryFolder { .. } => "rename_library_folder",
            Self::MoveLibraryFolder { .. } => "move_library_folder",
            Self::DeleteLibraryFolder { .. } => "delete_library_folder",
            Self::MoveAsset { .. } => "move_asset",
            Self::RenameAsset { .. } => "rename_asset",
            Self::PlaySound { .. } => "play_sound",
            Self::CreatePlaylist { .. } => "create_playlist",
            Self::UpdatePlaylist { .. } => "update_playlist",
            Self::MovePlaylist { .. } => "move_playlist",
            Self::DeletePlaylist { .. } => "delete_playlist",
            Self::ShowImage { .. } => "show_image",
            Self::HideImage { .. } => "hide_image",
            Self::RequestRolls { .. } => "request_rolls",
            Self::FulfillRollRequest { .. } => "fulfill_roll_request",
            Self::CancelRollRequest { .. } => "cancel_roll_request",
            Self::SetSoundPlayback { .. } => "set_sound_playback",
            Self::StopSound { .. } => "stop_sound",
        }
    }

    /// How `expected_version` is treated for this intent.
    #[must_use]
    pub fn version_policy(&self) -> VersionPolicy {
        match self {
            Self::RequestRolls { .. }
            | Self::CreateMap { .. }
            | Self::CreateToken { .. }
            | Self::CreateCharacter { .. }
            | Self::CreateJournalEntry { .. }
            | Self::SendMessage { .. }
            | Self::RollDice { .. }
            | Self::RegisterAsset { .. }
            | Self::ApplyFog { .. }
            | Self::StartCombat { .. }
            | Self::AddCombatant { .. }
            | Self::CreateJournalFolder { .. }
            | Self::CreateBoard { .. }
            | Self::CreateBoardNode { .. }
            | Self::CreateBoardEdge { .. }
            | Self::CreateZone { .. }
            | Self::CreateTrigger { .. }
            | Self::CreateLibraryFolder { .. }
            | Self::CreateItem { .. }
            | Self::InstantiateItem { .. }
            | Self::DuplicateItem { .. }
            | Self::CreatePlaylist { .. } => VersionPolicy::Create,
            // Plugins are configuration the GM owns: the last choice wins.
            Self::ShowImage { .. }
            | Self::MoveToken { .. }
            | Self::MoveBoardNode { .. }
            | Self::FireTrigger { .. }
            | Self::PlaySound { .. }
            | Self::SetSoundPlayback { .. }
            | Self::StopSound { .. }
            | Self::ResetFog { .. }
            | Self::InstallPlugin { .. }
            | Self::UninstallPlugin { .. }
            | Self::MoveTokenWithMode { .. }
            | Self::ResolvePluginReaction { .. }
            | Self::CancelPluginMovement { .. }
            | Self::ResolveActionReaction { .. }
            | Self::ContinuePluginAction { .. }
            | Self::ResolveActionSave { .. }
            | Self::CancelActionSaves { .. }
            | Self::CancelActionStack { .. }
            | Self::EndMaintainedEffect { .. }
            | Self::ExecutePluginAction { .. }
            | Self::ConfigurePluginFeature { .. }
            | Self::SetSystemPlugin { .. } => VersionPolicy::LastWriteWins,
            // Undo is an explicit act about history, not an edit of an entity's version.
            Self::VoidBatch { .. } | Self::CloseScene { .. } => VersionPolicy::LastWriteWins,
            // The plugin run is pinned by content hash, not by an entity version.
            Self::InvokePluginEntrypoint { .. } => VersionPolicy::LastWriteWins,
            Self::HideImage { .. }
            | Self::UpdatePlaylist { .. }
            | Self::MovePlaylist { .. }
            | Self::DeletePlaylist { .. }
            | Self::FulfillRollRequest { .. }
            | Self::CancelRollRequest { .. }
            | Self::AdvanceCalendarTime { .. }
            | Self::AdvanceGameTime { .. }
            | Self::UpdateItem { .. }
            | Self::TransferItem { .. }
            | Self::DeleteItem { .. }
            | Self::UpdateCampaignMeta { .. }
            | Self::UpdateMap { .. }
            | Self::DeleteMap { .. }
            | Self::UpdateToken { .. }
            | Self::DeleteToken { .. }
            | Self::DeleteCharacter { .. }
            | Self::UpdateCharacter { .. }
            | Self::SubmitCharacter { .. }
            | Self::ApproveCharacter { .. }
            | Self::ReturnCharacter { .. }
            | Self::ArchiveCharacter { .. }
            | Self::AssignCharacterOwner { .. }
            | Self::UpdateJournalEntry { .. }
            | Self::MoveJournalEntry { .. }
            | Self::DeleteJournalEntry { .. }
            | Self::RemoveCombatant { .. }
            | Self::RollInitiative { .. }
            | Self::SetInitiative { .. }
            | Self::NextTurn { .. }
            | Self::EndCombat { .. }
            | Self::RenameJournalFolder { .. }
            | Self::MoveJournalFolder { .. }
            | Self::DeleteJournalFolder { .. }
            | Self::UpdateBoard { .. }
            | Self::DeleteBoard { .. }
            | Self::UpdateBoardNode { .. }
            | Self::DeleteBoardNode { .. }
            | Self::UpdateBoardEdge { .. }
            | Self::DeleteBoardEdge { .. }
            | Self::UpdateZone { .. }
            | Self::SetZoneOcclusion { .. }
            | Self::SetZoneColor { .. }
            | Self::DeleteZone { .. }
            | Self::MergeZones { .. }
            | Self::SetConditions { .. }
            | Self::GiveItem { .. }
            | Self::UpdateTrigger { .. }
            | Self::DeleteTrigger { .. }
            | Self::RemoveTokenEffect { .. }
            | Self::RenameLibraryFolder { .. }
            | Self::MoveLibraryFolder { .. }
            | Self::DeleteLibraryFolder { .. }
            | Self::MoveAsset { .. }
            | Self::RenameAsset { .. } => VersionPolicy::Checked,
        }
    }

    /// The character a character intent targets.
    #[must_use]
    pub fn character_id(&self) -> Option<CharacterId> {
        match self {
            Self::CreateCharacter { id, .. }
            | Self::SetConditions { id, .. }
            | Self::GiveItem { id, .. }
            | Self::DeleteCharacter { id }
            | Self::UpdateCharacter { id, .. }
            | Self::SubmitCharacter { id }
            | Self::ApproveCharacter { id }
            | Self::ReturnCharacter { id }
            | Self::ArchiveCharacter { id }
            | Self::AssignCharacterOwner { id, .. } => Some(*id),
            _ => None,
        }
    }
}

/// Result of submitting an intent. A rejection is an expected outcome, not an error.
/// A repeated `intent_id` yields the original outcome again (ADR-0015).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum IntentOutcome {
    Accepted {
        /// Sequence number of the last event produced.
        seq: crate::ids::Seq,
    },
    Rejected {
        reason: crate::error::RejectReason,
    },
}

/// SHA-256 of an intent's payload (`expected_version` + `intent`), used to tell a genuine repeat
/// of an `intent_id` from a reuse of the id with different data (ADR-0015).
///
/// Persisted in `event_log`, so the canonical form (compact JSON of the tuple) must never change;
/// a snapshot test guards it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PayloadHash(pub [u8; 32]);

impl PayloadHash {
    /// Lowercase hex, 64 characters.
    #[must_use]
    pub fn to_hex(&self) -> String {
        use std::fmt::Write;
        self.0.iter().fold(String::with_capacity(64), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
    }

    /// Parses [`to_hex`](Self::to_hex) output.
    #[must_use]
    pub fn from_hex(hex: &str) -> Option<Self> {
        if hex.len() != 64 || !hex.is_ascii() {
            return None;
        }
        let mut bytes = [0u8; 32];
        for (i, byte) in bytes.iter_mut().enumerate() {
            *byte = u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok()?;
        }
        Some(Self(bytes))
    }
}

impl IntentEnvelope {
    /// Hash of everything except `intent_id`.
    #[must_use]
    pub fn payload_hash(&self) -> PayloadHash {
        use sha2::{Digest, Sha256};
        // Serializing protocol types cannot fail (no maps with non-string keys, no custom
        // serializers); an empty payload would still hash deterministically.
        let canonical =
            serde_json::to_vec(&(&self.expected_version, &self.intent)).unwrap_or_default();
        PayloadHash(Sha256::digest(&canonical).into())
    }
}
