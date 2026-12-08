//! Reading an installed package from the campaign folder (EV-1.5b).
//!
//! The archive used here is the real source-profile 3 fixture the plugin tool ships, so the test
//! exercises the same inspection path the application uses. The point of these tests is the
//! identity chain, not execution: the host still refuses package sources.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};

use dnd_plugin_host::{
    CancelHandle, ExecutionTrust, HelperLocation, Host, HostError, HostPolicy, InvokeRequest,
};
use dnd_plugin_runner::installed::{PLUGIN_DIR, is_package, load_installed};
use dnd_plugin_runner::{RunError, RunErrorKind};

const SERVER_ARCHIVE: &[u8] =
    include_bytes!("../../../tools/plugin-tool/tests/fixtures/source-server.dndplugin");
const CLIENT_ARCHIVE: &[u8] =
    include_bytes!("../../../tools/plugin-tool/tests/fixtures/source-client.dndplugin");
const SERVER_SHA: &str = "5e25b436f5a1b93c1288d22de3c8bac52b19c4bd24ece82fd9112f49bd6c0cca";

fn campaign_with(archive: &[u8], name: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let plugins = dir.path().join(PLUGIN_DIR);
    std::fs::create_dir_all(&plugins).unwrap();
    std::fs::write(plugins.join(format!("{name}.dndplugin")), archive).unwrap();
    let root = dir.path().to_path_buf();
    (dir, root)
}

#[test]
fn an_installed_source_package_becomes_a_pinned_source() {
    let (_dir, folder) = campaign_with(SERVER_ARCHIVE, SERVER_SHA);
    let source = load_installed(&folder, "cli-source-server", SERVER_SHA, 7).unwrap();

    assert_eq!(source.id(), "cli-source-server");
    assert_eq!(source.sha256(), SERVER_SHA);
    assert_eq!(source.generation(), 7);
    assert_eq!(source.trust(), ExecutionTrust::UntrustedPackage);
    assert!(is_package(&source));
    // The server module is the runnable half; its text must be the package's, not a summary.
    assert!(
        !source.source_text().is_empty(),
        "the server module was read"
    );
}

#[test]
fn a_missing_archive_is_reported_as_missing() {
    let dir = tempfile::tempdir().unwrap();
    let error = load_installed(dir.path(), "absent", SERVER_SHA, 1).unwrap_err();
    assert!(matches!(
        error,
        RunError::Package {
            kind: RunErrorKind::PackageMissing,
            ..
        }
    ));
    assert_eq!(error.code(), "package_missing");
}

#[test]
fn the_recorded_hash_must_match_the_file() {
    // The client fixture stored under the server's hash: the folder and the campaign disagree.
    let (_dir, folder) = campaign_with(CLIENT_ARCHIVE, SERVER_SHA);
    let error = load_installed(&folder, "cli-source-server", SERVER_SHA, 1).unwrap_err();
    assert!(matches!(
        error,
        RunError::Package {
            kind: RunErrorKind::PackageHashMismatch,
            ..
        }
    ));
    assert_eq!(error.code(), "package_hash_mismatch");
}

#[test]
fn a_legacy_archive_is_not_a_source_package() {
    // A declarative package (format 1/2) is valid but not executable; the loader says so.
    let dir = tempfile::tempdir().unwrap();
    let source_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/system-generic-d6");
    let bytes = dnd_plugin::pack_directory(&source_dir).unwrap();
    let sha = dnd_plugin::hex_sha256(&bytes);
    let plugins = dir.path().join(PLUGIN_DIR);
    std::fs::create_dir_all(&plugins).unwrap();
    std::fs::write(plugins.join(format!("{sha}.dndplugin")), &bytes).unwrap();

    let error = load_installed(dir.path(), "system-generic-d6", &sha, 1).unwrap_err();
    assert!(
        matches!(
            error,
            RunError::Package {
                kind: RunErrorKind::PackageNotSource,
                ..
            }
        ),
        "expected package_not_source, got {error}"
    );
    assert_eq!(error.code(), "package_not_source");
}

#[test]
fn garbage_bytes_are_refused_by_inspection() {
    let dir = tempfile::tempdir().unwrap();
    let bytes = b"not a zip at all".to_vec();
    let sha = dnd_plugin::hex_sha256(&bytes);
    let plugins = dir.path().join(PLUGIN_DIR);
    std::fs::create_dir_all(&plugins).unwrap();
    std::fs::write(plugins.join(format!("{sha}.dndplugin")), &bytes).unwrap();

    let error = load_installed(dir.path(), "broken", &sha, 1).unwrap_err();
    assert!(
        matches!(
            error,
            RunError::Package {
                kind: RunErrorKind::PackageInvalid,
                ..
            }
        ),
        "expected package_invalid, got {error}"
    );
}

#[test]
fn an_identity_must_be_a_lowercase_archive_hash() {
    let (_dir, folder) = campaign_with(SERVER_ARCHIVE, SERVER_SHA);
    for bad in ["", "abc", &"A".repeat(64), &"g".repeat(64)] {
        let error = load_installed(&folder, "x", bad, 1).unwrap_err();
        // No file can be named by an invalid hash, so this is reported as missing.
        assert_eq!(error.code(), "package_missing", "{bad}");
    }
    // A valid hash with generation zero reaches the constructor and is refused there.
    let error = load_installed(&folder, "cli-source-server", SERVER_SHA, 0).unwrap_err();
    assert_eq!(error.code(), "package_invalid");
}

#[test]
fn the_host_refuses_package_sources_before_starting_a_process() {
    let (_dir, folder) = campaign_with(SERVER_ARCHIVE, SERVER_SHA);
    let source = load_installed(&folder, "cli-source-server", SERVER_SHA, 1).unwrap();
    let host = Host::new(
        HostPolicy::v0(),
        // A path that cannot exist: reaching it would mean the gate did not fire.
        HelperLocation::Explicit(PathBuf::from("/nonexistent/dnd-plugin-helper")),
    )
    .unwrap();

    let error = host
        .invoke(InvokeRequest {
            campaign: "campaign-a",
            attempt: 1,
            source: &source,
            input: "{}",
            sdk: Default::default(),
            cancel: CancelHandle::new(),
        })
        .unwrap_err();
    assert!(matches!(error, HostError::UntrustedSource(_)), "{error:?}");
    assert_eq!(error.code(), "untrusted_source");
}
