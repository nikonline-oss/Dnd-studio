//! WS/HTTP client for the session server (ADR-0022) and the signed plugin catalog.
//!
//! See `README.md` for scope and dependency boundaries.

mod bounded_body;
mod catalog;
mod connection;
mod error;
mod http;

pub use catalog::{CatalogClient, CatalogLimits, cached_path};
pub use connection::{ConnectOptions, Connection, Incoming, Status};
pub use error::NetError;
pub use http::{CreatedSession, HttpClient, Joined, SessionInfo, normalize_base, parse_invite};
