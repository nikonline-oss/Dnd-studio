//! What each recipient may see (ADR-0022). GM and Co-GM see everything; players and spectators
//! see the players' view:
//!
//! - maps marked `visible_to_players` or linked by a shared card on a shared board, with their fog and combats;
//! - tokens that are `visible`, not on the GM layer, on a visible map;
//! - combatants of visible combats whose token (if any) is visible;
//! - journal entries open to players, and the folders on their way to the root (ADR-0021);
//! - assets used by a visible map or token;
//! - chat messages not hidden for GM roles;
//! - boards shown to players, their nodes open to players, and edges open to players between two
//!   visible nodes (ADR-0024); pictures on visible nodes;
//! - characters players may know about (active PCs, characters on visible tokens or in visible
//!   combats), with sheets reduced to the fields their system marks `visible_to_players` (ADR-0049);
//! - users and campaign metadata as they are;
//! - effects on visible tokens (ADR-0024);
//! - never zones or triggers (ADR-0024).
//!
//! Every wire snapshot is built by [`personal_snapshot`] from a [`Viewer`] (the role and, when
//! known, the person); `snapshot_for` and `snapshot_for_user` are shorthands for it (ADR-0054).
//!
//! A batch reaches players with hidden events replaced by [`dnd_protocol::Event::Redacted`], so sequence numbers
//! stay contiguous. When an entity that exists before and after the batch becomes visible or
//! hidden (a map revealed, a token moved off the GM layer, an entry shared), patching the
//! players' copy event by event is not possible: they get a fresh snapshot instead.

mod access;
mod delta;
mod media;
mod projection;
mod snapshot;
mod viewer;

pub use access::PlayersSee;
pub(crate) use access::map_visible_to_players;
pub use delta::{ForPlayers, filter_for_players, may_change_visibility};
pub use media::{journal_pictures, journal_playlists};
pub use projection::{players_state, public_character, public_token, token_fields};
pub use snapshot::{personal_snapshot, snapshot_for, snapshot_for_user};
pub use viewer::{Viewer, chat_visible_to_players, sees_everything};
