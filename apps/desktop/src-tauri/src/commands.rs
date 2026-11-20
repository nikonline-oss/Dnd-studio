//! Typed IPC façade. Each module owns one group of commands and its existing policies.
//! Command-module re-exports also carry the Tauri/Specta helper macros, so registration in
//! lib.rs continues to use the same paths, command names and event types.

mod app;
mod campaign;
mod connection;
mod events;
mod intents;
mod pending;
mod plugins;
mod queries;
mod remote;
mod state;

pub use app::*;
pub use campaign::*;
pub use events::{GameEventsEmitted, GameSnapshotReplaced, RemoteStatusChanged};
pub use intents::*;
pub use pending::*;
pub use plugins::*;
pub use queries::*;
pub use remote::*;
pub use state::{AppState, Dirs, init_dirs};
