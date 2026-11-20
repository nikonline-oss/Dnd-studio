//! The existing journal media prefixes share one UUID parser.

use dnd_protocol::{AssetId, Uuid};

/// The pictures a journal text shows: `![…](asset:<asset id>)` (ADR-0024).
pub fn journal_pictures(markdown: &str) -> impl Iterator<Item = AssetId> + '_ {
    linked_ids(markdown, "](asset:").map(AssetId)
}

pub fn journal_playlists(markdown: &str) -> impl Iterator<Item = dnd_protocol::PlaylistId> + '_ {
    linked_ids(markdown, "](playlist:").map(dnd_protocol::PlaylistId)
}

fn linked_ids<'a>(markdown: &'a str, prefix: &'static str) -> impl Iterator<Item = Uuid> + 'a {
    markdown
        .split(prefix)
        .skip(1)
        .filter_map(|rest| rest.split(')').next()?.trim().parse().ok())
}
