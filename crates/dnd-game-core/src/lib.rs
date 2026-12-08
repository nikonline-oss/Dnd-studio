//! Deterministic game core: state, apply(intent) -> events, role permissions. No I/O.
//!
//! ```text
//! apply(state, intent, actor, rng) -> Result<Vec<Event>, RuleError>   // decide
//! evolve(state, event)                                                 // apply a fact
//! ```
//!
//! The session server and the desktop app's local "server" run exactly this pipeline (ADR-0001).

mod apply;
mod assets;
mod boards;
mod calendar;
mod characters;
mod chat;
pub use chat::dice_roll_dto;
mod combat;
mod economy;
mod effects;
mod game_time;
mod items;
mod rules_view;
mod saves;
mod sheet_actions;
pub use economy::view as turn_economy_view;
pub use effects::{expire_due_effects, next_real_deadline};
pub use rules_view::view as rules_view;
mod evolve;
mod fog;
mod interruptions;
mod journal;
mod library;
mod maintained;
mod mechanics;
mod modifiers;
pub use modifiers::{active_conditions, active_modifier_labels, effective_fields};
pub mod blueprint;
pub mod form_visibility;
mod permissions;
mod playlists;
mod plugins;
mod recent;
mod resources;
mod rng;
mod roll_requests;
mod rule_eval;
mod spatial;
mod state;
pub mod state_checkpoint;
mod triggers;
mod users;
mod visibility;
pub mod void_policy;
mod zone_union;
mod zones;

pub use apply::{
    ExecutionTrace, MAX_DESCRIPTION_LEN, MAX_NAME_LEN, MAX_RESOLUTION_ROUNDS, RuleError,
    StageTrace, apply, apply_traced, current_version,
};
pub use combat::{initiative_expression, turn_order, turn_order_cmp};
pub use evolve::{evolve, evolve_all};
pub use permissions::{Actor, authorize};
pub use plugins::{
    CharacterFields, SheetContext, SheetValues, check_plugin, default_sheet, inventory_names,
    public_sheet_values, sheet_values,
};
pub use recent::{IntentWindow, Recall, RecentIntents};
pub use rng::{GameRng, SplitMix64};
pub use state::GameState;
pub use state_checkpoint::{
    CheckpointError, JournalChain, STATE_FORMAT_VERSION, StateCheckpoint, StateHash,
    canonical_state_bytes, replay_from, state_hash,
};
pub use users::join;
pub use visibility::{
    ForPlayers, PlayersSee, Viewer, chat_visible_to_players, filter_for_players, journal_pictures,
    may_change_visibility, personal_snapshot, players_state, public_character, public_token,
    sees_everything, snapshot_for, snapshot_for_user, token_fields,
};
