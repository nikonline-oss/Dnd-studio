//! HTTP API façade (CLAUDE.md §7, ADR-0022). Route wiring remains in lib.rs.
//! Each module owns its request/response DTOs and the corresponding handler policy.
//! Creation, joins, session operations, history, downloads and uploads retain explicit boundaries.

mod create;
mod downloads;
mod history;
mod join;
mod sessions;
mod status;
mod uploads;

pub use create::{CreatedSession, create_session};
pub use downloads::{asset, plugin_package};
pub use history::{ChatPage, chat_history, roll_statistics};
pub use join::{JoinRequest, Joined, join_session};
pub use sessions::{SessionInfo, export_session, session_info, stop_session};
pub use status::{Health, health, home};
pub use uploads::upload_asset;
