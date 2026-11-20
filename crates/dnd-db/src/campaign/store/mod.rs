//! Concrete SQLite adapters; only the projection owns transactions.
pub(super) mod assets;
pub(super) mod boards;
pub(super) mod characters;
pub(super) mod chat;
pub(super) mod combat;
pub(super) mod effects;
pub(super) mod items;
pub(super) mod journal;
mod json;
pub(super) mod library_folders;
pub(super) mod maps;
pub(super) mod playlists;
pub(super) mod plugins;
pub(super) mod roll_requests;
pub(super) mod runtime;
pub(super) mod tokens;
pub(super) mod triggers;
pub(super) mod users;
