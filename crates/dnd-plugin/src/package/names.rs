//! Whole-name whitelist for package entries.

use super::AssetFormat;

pub const MANIFEST_FILE: &str = "manifest.json";
pub const SYSTEM_FILE: &str = "system.json";
pub const THEME_FILE: &str = "theme.json";
pub const SERVER_MODULE: &str = "modules/server.js";
pub const CLIENT_MODULE: &str = "modules/client.js";
pub(super) const SHEET_DIR: &str = "sheet/";
pub(super) const COMPENDIA_DIR: &str = "compendia/";
pub(super) const TRIGGERS_DIR: &str = "triggers/";
pub(super) const ASSETS_DIR: &str = "assets/";
/// Longest file name (without the folder) of a document in `sheet/` or `compendia/`.
const MAX_DOC_NAME: usize = 64;

pub(super) enum Entry {
    Theme,
    Manifest,
    System,
    Sheet,
    Compendium,
    TriggerTemplate,
    Source,
    Asset { sha256: String, format: AssetFormat },
}

/// Whether a package may contain this name (see [`classify`]).
pub(crate) fn is_package_name(name: &str) -> bool {
    classify(name).is_some()
}

/// The experimental source-only profile admits no declarative payload or folder entries.
pub(super) fn classify_executable_source(name: &str) -> Option<Entry> {
    match name {
        MANIFEST_FILE => Some(Entry::Manifest),
        SERVER_MODULE | CLIENT_MODULE => Some(Entry::Source),
        _ => None,
    }
}

/// The only names a package may contain.
pub(super) fn classify(name: &str) -> Option<Entry> {
    match name {
        THEME_FILE => return Some(Entry::Theme),
        MANIFEST_FILE => return Some(Entry::Manifest),
        SYSTEM_FILE => return Some(Entry::System),
        _ => {}
    }
    if let Some(file) = name.strip_prefix(SHEET_DIR) {
        return is_doc_name(file).then_some(Entry::Sheet);
    }
    if let Some(file) = name.strip_prefix(COMPENDIA_DIR) {
        return is_doc_name(file).then_some(Entry::Compendium);
    }
    if let Some(file) = name.strip_prefix(TRIGGERS_DIR) {
        return is_doc_name(file).then_some(Entry::TriggerTemplate);
    }
    let file = name.strip_prefix(ASSETS_DIR)?;
    let (sha256, ext) = file.split_once('.')?;
    let format = match ext {
        "webp" => AssetFormat::Webp,
        "png" => AssetFormat::Png,
        _ => return None,
    };
    is_sha256_hex(sha256).then(|| Entry::Asset {
        sha256: sha256.to_owned(),
        format,
    })
}

/// `[a-z0-9][a-z0-9._-]*\.json`, no folders.
fn is_doc_name(file: &str) -> bool {
    file.len() <= MAX_DOC_NAME
        && file.strip_suffix(".json").is_some_and(|stem| {
            stem.bytes()
                .next()
                .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
                && stem.bytes().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
                })
        })
}

fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
