//! In-memory game state.

use std::collections::BTreeMap;

use dnd_protocol::{
    AssetDto, AssetId, BoardDto, BoardEdgeDto, BoardEdgeId, BoardId, BoardNodeDto, BoardNodeId,
    CampaignMeta, CharacterDto, CharacterId, CombatDto, CombatId, CombatantDto, CombatantId,
    FogDto, JournalEntryDto, JournalEntryId, JournalEntryKind, JournalEntryMeta, JournalFolderDto,
    JournalFolderId, JournalTable, LibraryFolderDto, LibraryFolderId, MapDto, MapId, PluginDto,
    Seq, Snapshot, SoundDto, SystemRulesDto, TokenDto, TokenId, TriggerDto, TriggerId, UserDto,
    UserId, Version, ZoneDto, ZoneId,
};

/// The authoritative state the core reasons about. Ordered maps keep iteration (and therefore
/// produced events) deterministic.
///
/// `Serialize`/`Deserialize` exist for journal checkpoints (ADR-0071), not for the wire: nothing
/// here is a protocol type, and no `specta` derive is added. Playback (`sounds`) is excluded from
/// the canonical hash by `state_checkpoint::canonical_state_bytes`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GameState {
    pub presented_image: Option<dnd_protocol::model::PresentedImageDto>,
    pub items: BTreeMap<dnd_protocol::ItemId, dnd_protocol::ItemDto>,
    pub plugin_runtime: dnd_protocol::PluginRuntime,
    pub campaign: CampaignMeta,
    pub maps: BTreeMap<MapId, MapDto>,
    pub tokens: BTreeMap<TokenId, TokenDto>,
    pub characters: BTreeMap<CharacterId, CharacterDto>,
    /// Known users. Not changed by intents: participants join through the session server.
    pub users: BTreeMap<UserId, UserDto>,
    pub journal: BTreeMap<JournalEntryId, JournalEntryDto>,
    /// Journal folders (ADR-0021).
    pub journal_folders: BTreeMap<JournalFolderId, JournalFolderDto>,
    pub assets: BTreeMap<AssetId, AssetDto>,
    /// Fog of war by map; maps without fog have no entry (ADR-0019).
    pub fog: BTreeMap<MapId, FogDto>,
    /// Combats (at most one per map) and their combatants (ADR-0020).
    pub combats: BTreeMap<CombatId, CombatDto>,
    pub combatants: BTreeMap<CombatantId, CombatantDto>,
    /// Plugins installed in the campaign, by id (ADR-0023).
    pub plugins: BTreeMap<String, PluginDto>,
    /// The campaign's system plugin; its rules govern sheets and rolls.
    pub system_plugin: Option<String>,
    /// Boards with their nodes and edges (ADR-0024).
    pub boards: BTreeMap<BoardId, BoardDto>,
    pub board_nodes: BTreeMap<BoardNodeId, BoardNodeDto>,
    pub board_edges: BTreeMap<BoardEdgeId, BoardEdgeDto>,
    /// Zones on maps, watched by triggers (ADR-0024).
    pub zones: BTreeMap<ZoneId, ZoneDto>,
    /// Triggers the core runs after intents (ADR-0024).
    pub triggers: BTreeMap<TriggerId, TriggerDto>,
    /// Folders of the image and audio libraries (ADR-0026).
    pub library_folders: BTreeMap<LibraryFolderId, LibraryFolderDto>,
    /// Looping or paused sounds (not persisted: a campaign opens in silence).
    pub sounds: BTreeMap<AssetId, SoundDto>,
    pub playlists: BTreeMap<dnd_protocol::PlaylistId, dnd_protocol::PlaylistDto>,
    /// Temporary effects on tokens (ADR-0024).
    pub effects: BTreeMap<dnd_protocol::EffectId, dnd_protocol::TokenEffectDto>,
    /// Manual rolls triggers asked for; fulfilled or cancelled by intents.
    pub roll_requests: BTreeMap<dnd_protocol::RollRequestId, dnd_protocol::RollRequestDto>,
    /// Executable plugin store rows, keyed by package content hash and then store key (ADR-0075).
    ///
    /// String-keyed namespaces and rows serialize as authoritative checkpoint data. Network
    /// snapshots omit them; player projections clear them explicitly.
    pub plugin_store: dnd_protocol::plugin_store::PluginStoreState,
}

impl GameState {
    /// An empty campaign with the given name.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            items: BTreeMap::new(),
            plugin_runtime: Default::default(),
            plugin_store: BTreeMap::new(),
            campaign: CampaignMeta {
                game_clock: Default::default(),
                name: name.into(),
                description: String::new(),
                token_inspector: dnd_protocol::TokenInspectorPolicy::base(),
                item_states: Vec::new(),
                visibility: Default::default(),
                version: Version::INITIAL,
            },
            presented_image: None,
            maps: BTreeMap::new(),
            tokens: BTreeMap::new(),
            characters: BTreeMap::new(),
            users: BTreeMap::new(),
            journal: BTreeMap::new(),
            journal_folders: BTreeMap::new(),
            assets: BTreeMap::new(),
            fog: BTreeMap::new(),
            combats: BTreeMap::new(),
            combatants: BTreeMap::new(),
            plugins: BTreeMap::new(),
            system_plugin: None,
            boards: BTreeMap::new(),
            board_nodes: BTreeMap::new(),
            board_edges: BTreeMap::new(),
            zones: BTreeMap::new(),
            triggers: BTreeMap::new(),
            library_folders: BTreeMap::new(),
            sounds: BTreeMap::new(),
            playlists: BTreeMap::new(),
            effects: BTreeMap::new(),
            roll_requests: BTreeMap::new(),
        }
    }

    /// The rules of the campaign's system plugin, if it has one.
    #[must_use]
    pub fn rules(&self) -> Option<&SystemRulesDto> {
        self.system_plugin
            .as_ref()
            .and_then(|id| self.plugins.get(id))
            .and_then(|p| p.system.as_ref())
    }

    /// Rebuilds state from a snapshot. Journal texts are not part of a snapshot (fetched per
    /// entry), so rebuilt entries have an empty `markdown`.
    #[must_use]
    pub fn from_snapshot(snapshot: Snapshot) -> Self {
        Self {
            presented_image: snapshot.presented_image,
            items: snapshot.items.into_iter().map(|i| (i.id, i)).collect(),
            plugin_runtime: snapshot.plugin_runtime,
            // The wire snapshot never carries GM-only plugin data (ADR-0075), so a snapshot-based
            // rebuild starts empty; the authoritative side loads the rows from its own table.
            plugin_store: BTreeMap::new(),
            campaign: snapshot.campaign,
            maps: snapshot.maps.into_iter().map(|m| (m.id, m)).collect(),
            tokens: snapshot.tokens.into_iter().map(|t| (t.id, t)).collect(),
            characters: snapshot.characters.into_iter().map(|c| (c.id, c)).collect(),
            users: snapshot.users.into_iter().map(|u| (u.id, u)).collect(),
            journal: snapshot
                .journal
                .into_iter()
                .map(|m| {
                    let entry = JournalEntryDto {
                        id: m.id,
                        folder_id: m.folder_id,
                        title: m.title,
                        markdown: String::new(),
                        // The kind survives; the cells come with the entry (texts are fetched too).
                        table: (m.kind == JournalEntryKind::Table).then(|| JournalTable {
                            columns: Vec::new(),
                            rows: Vec::new(),
                        }),
                        sort_order: m.sort_order,
                        visibility: m.visibility,
                        players_can_edit: m.players_can_edit,
                        author: m.author,
                        version: m.version,
                    };
                    (entry.id, entry)
                })
                .collect(),
            journal_folders: snapshot
                .journal_folders
                .into_iter()
                .map(|f| (f.id, f))
                .collect(),
            assets: snapshot.assets.into_iter().map(|a| (a.id, a)).collect(),
            fog: snapshot.fog.into_iter().map(|f| (f.map_id, f)).collect(),
            combats: snapshot.combats.into_iter().map(|c| (c.id, c)).collect(),
            combatants: snapshot.combatants.into_iter().map(|c| (c.id, c)).collect(),
            plugins: snapshot
                .plugins
                .into_iter()
                .map(|p| (p.id.clone(), p))
                .collect(),
            system_plugin: snapshot.system_plugin,
            boards: snapshot.boards.into_iter().map(|b| (b.id, b)).collect(),
            board_nodes: snapshot
                .board_nodes
                .into_iter()
                .map(|n| (n.id, n))
                .collect(),
            board_edges: snapshot
                .board_edges
                .into_iter()
                .map(|e| (e.id, e))
                .collect(),
            zones: snapshot.zones.into_iter().map(|z| (z.id, z)).collect(),
            triggers: snapshot.triggers.into_iter().map(|t| (t.id, t)).collect(),
            library_folders: snapshot
                .library_folders
                .into_iter()
                .map(|f| (f.id, f))
                .collect(),
            playlists: snapshot.playlists.into_iter().map(|p| (p.id, p)).collect(),
            sounds: snapshot
                .sounds
                .into_iter()
                .map(|s| (s.asset_id, s))
                .collect(),
            effects: snapshot.effects.into_iter().map(|e| (e.id, e)).collect(),
            roll_requests: snapshot
                .roll_requests
                .into_iter()
                .map(|r| (r.id, r))
                .collect(),
        }
    }

    /// Full (unfiltered) snapshot as of `seq`.
    #[must_use]
    pub fn to_snapshot(&self, seq: Seq) -> Snapshot {
        Snapshot {
            presented_image: self.presented_image.clone(),
            rules_view: crate::rules_view(self),
            items: self.items.values().cloned().collect(),
            plugin_runtime: self.plugin_runtime.clone(),
            seq,
            campaign: self.campaign.clone(),
            token_inspector: Vec::new(),
            maps: self.maps.values().cloned().collect(),
            tokens: self.tokens.values().cloned().collect(),
            characters: self.characters.values().cloned().collect(),
            users: self.users.values().cloned().collect(),
            journal: self.journal.values().map(JournalEntryMeta::from).collect(),
            journal_folders: self.journal_folders.values().cloned().collect(),
            assets: self.assets.values().cloned().collect(),
            fog: self.fog.values().cloned().collect(),
            combats: self.combats.values().cloned().collect(),
            combatants: self.combatants.values().cloned().collect(),
            // Chat history is kept by the server layer, not by the core.
            chat: Vec::new(),
            plugins: self.plugins.values().cloned().collect(),
            system_plugin: self.system_plugin.clone(),
            boards: self.boards.values().cloned().collect(),
            board_nodes: self.board_nodes.values().cloned().collect(),
            board_edges: self.board_edges.values().cloned().collect(),
            zones: self.zones.values().cloned().collect(),
            triggers: self.triggers.values().cloned().collect(),
            library_folders: self.library_folders.values().cloned().collect(),
            sounds: self.sounds.values().cloned().collect(),
            playlists: self.playlists.values().cloned().collect(),
            effects: self.effects.values().cloned().collect(),
            roll_requests: self.roll_requests.values().cloned().collect(),
        }
    }

    /// Tokens placed on `map_id`, in id order.
    pub fn tokens_on(&self, map_id: MapId) -> impl Iterator<Item = &TokenDto> {
        self.tokens.values().filter(move |t| t.map_id == map_id)
    }
}
