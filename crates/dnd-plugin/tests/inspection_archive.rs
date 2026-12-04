//! ZIP defenses and actual-byte budgets through the new public inspector.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::io::{Cursor, Write};

use common::inspection as fixture;
use dnd_plugin::inspection::*;
use dnd_plugin::{PackageLimits, PluginError};
use serde_json::json;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

fn error(bytes: &[u8], limits: InspectionLimits) -> PluginError {
    inspect_executable_package(bytes, limits).unwrap_err()
}

#[test]
fn only_exact_source_profile_files_are_accepted() {
    for name in [
        "../manifest.json",
        "/manifest.json",
        "C:/modules/server.js",
        "modules/../server.js",
        "modules\\server.js",
        "modules/Server.js",
        "modules/nested/server.js",
        "modules/server.ts",
        "modules/server.js.map",
        "modules/server.qjbc",
        "modules/other.js",
        "modules/",
        "sheet/",
        "system.json",
        "theme.json",
        "sheet/x.json",
        "compendia/x.json",
        "triggers/x.json",
        "forms/x.yaml",
        "README.md",
    ] {
        let err = error(
            &fixture::package().file(name, b"{}".as_slice()).build(),
            InspectionLimits::DEFAULT,
        );
        assert_eq!(err.code(), "unexpected_file", "{name}");
        assert!(err.to_string().contains(&format!("{name:?}")), "{err}");
    }
    let bytes = common::png();
    assert_eq!(
        error(
            &fixture::package()
                .file(&common::asset_name(&bytes, "png"), bytes)
                .build(),
            InspectionLimits::DEFAULT
        )
        .code(),
        "unexpected_file"
    );
}

#[test]
fn source_cap_is_independent_of_json_and_counts_exact_uncompressed_bytes() {
    let mut limits = InspectionLimits::DEFAULT;
    let manifest_len = serde_json::to_vec_pretty(&fixture::manifest())
        .unwrap()
        .len() as u64;
    let source = vec![b' '; manifest_len as usize + 20];
    let bytes = fixture::package().file(SERVER_MODULE, source).build();
    limits.package.max_json_bytes = manifest_len;
    limits.max_source_bytes = manifest_len + 20;
    assert!(inspect_executable_package(&bytes, limits).is_ok());
    limits.max_source_bytes -= 1;
    let err = error(&bytes, limits);
    assert_eq!(err.code(), "too_large");
    assert!(err.to_string().contains(SERVER_MODULE));
}

#[test]
fn json_cap_is_exact_and_not_the_source_cap() {
    let bytes = fixture::package().build();
    let mut limits = InspectionLimits::DEFAULT;
    limits.package.max_json_bytes = serde_json::to_vec_pretty(&fixture::manifest())
        .unwrap()
        .len() as u64;
    assert!(inspect_executable_package(&bytes, limits).is_ok());
    limits.package.max_json_bytes -= 1;
    let err = error(&bytes, limits);
    assert_eq!(err.code(), "too_large");
    assert!(err.to_string().contains("manifest.json"));
}

#[test]
fn aggregate_counts_manifest_and_both_modules_in_either_zip_order() {
    let mut manifest = fixture::manifest();
    manifest["entrypoints"]["client"] = json!(CLIENT_MODULE);
    let json = serde_json::to_vec_pretty(&manifest).unwrap();
    let server = b"server";
    let client = b"client";
    for entries in [
        vec![
            ("manifest.json", json.as_slice()),
            (SERVER_MODULE, server.as_slice()),
            (CLIENT_MODULE, client.as_slice()),
        ],
        vec![
            (CLIENT_MODULE, client.as_slice()),
            (SERVER_MODULE, server.as_slice()),
            ("manifest.json", json.as_slice()),
        ],
    ] {
        let bytes = fixture::stored(&entries);
        let mut limits = InspectionLimits::DEFAULT;
        limits.package.max_total_bytes = (json.len() + server.len() + client.len()) as u64;
        assert!(inspect_executable_package(&bytes, limits).is_ok());
        limits.package.max_total_bytes -= 1;
        let err = error(&bytes, limits);
        assert_eq!(err.code(), "too_large");
        assert!(err.to_string().contains("unpacked package"));
    }
}

#[test]
fn compressed_size_and_entry_count_caps_apply_before_extraction() {
    let bytes = fixture::with_client().build();
    let mut limits = InspectionLimits::DEFAULT;
    limits.package.max_package_bytes = bytes.len() as u64;
    limits.package.max_entries = 3;
    assert!(inspect_executable_package(&bytes, limits).is_ok());
    let mut one_less = limits;
    one_less.package.max_package_bytes -= 1;
    assert_eq!(error(&bytes, one_less).code(), "too_large");
    one_less = limits;
    one_less.package.max_entries = 2;
    assert_eq!(error(&bytes, one_less).code(), "too_large");
    limits.package.max_package_bytes = 0;
    assert_eq!(error(b"not a ZIP", limits).code(), "too_large");
    limits = InspectionLimits::DEFAULT;
    limits.package.max_entries = 0;
    assert_eq!(error(&bytes, limits).code(), "too_large");
}

#[test]
fn zero_source_budget_accepts_only_empty_utf8_and_zero_document_budgets_reject() {
    let mut limits = InspectionLimits::DEFAULT;
    limits.max_source_bytes = 0;
    assert!(
        inspect_executable_package(
            &fixture::package().file(SERVER_MODULE, Vec::new()).build(),
            limits
        )
        .is_ok()
    );
    assert_eq!(
        error(&fixture::package().build(), limits).code(),
        "too_large"
    );
    limits = InspectionLimits::DEFAULT;
    limits.package.max_json_bytes = 0;
    assert_eq!(
        error(&fixture::package().build(), limits).code(),
        "too_large"
    );
    limits = InspectionLimits::DEFAULT;
    limits.package.max_total_bytes = 0;
    assert_eq!(
        error(&fixture::package().build(), limits).code(),
        "too_large"
    );
}

#[test]
fn maximum_integer_limits_do_not_overflow_the_bounded_reader() {
    let limits = InspectionLimits {
        max_source_bytes: u64::MAX,
        package: PackageLimits {
            max_package_bytes: u64::MAX,
            max_entries: usize::MAX,
            max_json_bytes: u64::MAX,
            max_asset_bytes: u64::MAX,
            max_total_bytes: u64::MAX,
        },
    };
    assert!(inspect_executable_package(&fixture::with_client().build(), limits).is_ok());
}

#[test]
fn compressed_source_bomb_stops_at_actual_byte_budget() {
    let bytes = fixture::package()
        .file(SERVER_MODULE, vec![b' '; 256 * 1024])
        .build();
    assert!(bytes.len() < 4096);
    let limits = InspectionLimits {
        max_source_bytes: 1024,
        ..InspectionLimits::DEFAULT
    };
    assert_eq!(error(&bytes, limits).code(), "too_large");
}

#[test]
fn duplicate_zip_names_are_rejected_before_a_manifest_can_select_one() {
    let json = serde_json::to_vec(&fixture::manifest()).unwrap();
    let mut bytes = fixture::stored(&[
        ("manifest.json", &json),
        (SERVER_MODULE, fixture::SOURCE),
        ("modules/serveq.js", b"shadow"),
    ]);
    let from = b"modules/serveq.js";
    let to = SERVER_MODULE.as_bytes();
    assert_eq!(from.len(), to.len());
    let offsets = fixture::records(&bytes, from);
    assert_eq!(offsets.len(), 2);
    for offset in offsets {
        bytes[offset..offset + from.len()].copy_from_slice(to);
    }
    let err = error(&bytes, InspectionLimits::DEFAULT);
    assert_eq!(err.code(), "invalid_archive");
    assert!(err.to_string().contains("duplicate"));
}

#[test]
fn local_header_name_mismatch_and_real_overlapping_entries_are_rejected() {
    let json = serde_json::to_vec(&fixture::manifest()).unwrap();
    let mut bytes = fixture::stored(&[("manifest.json", &json), (SERVER_MODULE, fixture::SOURCE)]);
    let local = fixture::records(&bytes, b"PK\x03\x04")[1];
    bytes[local + 30] = b'n';
    assert_eq!(
        error(&bytes, InspectionLimits::DEFAULT).code(),
        "invalid_archive"
    );
    let err = error(&fixture::overlapping_archive(), InspectionLimits::DEFAULT);
    assert_eq!(err.code(), "invalid_archive");
    assert!(err.to_string().contains("overlapping"), "{err}");
}

#[test]
fn encryption_and_symlink_source_entries_cannot_pass_inspection() {
    let json = serde_json::to_vec(&fixture::manifest()).unwrap();
    let mut bytes = fixture::stored(&[("manifest.json", &json), (SERVER_MODULE, fixture::SOURCE)]);
    let local = fixture::records(&bytes, b"PK\x03\x04")[1];
    let central = fixture::records(&bytes, b"PK\x01\x02")[1];
    bytes[local + 6] |= 1;
    bytes[central + 8] |= 1;
    // The ZIP reader refuses a password-required entry before exposing its body.
    assert_eq!(
        error(&bytes, InspectionLimits::DEFAULT).code(),
        "invalid_archive"
    );
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    zip.start_file("manifest.json", options).unwrap();
    zip.write_all(&json).unwrap();
    zip.add_symlink(SERVER_MODULE, "/etc/passwd", options)
        .unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    assert_eq!(
        error(&bytes, InspectionLimits::DEFAULT).code(),
        "unsafe_entry"
    );
}

#[test]
fn corrupt_source_crc_and_truncated_or_non_zip_inputs_are_rejected() {
    let json = serde_json::to_vec(&fixture::manifest()).unwrap();
    let original = fixture::stored(&[("manifest.json", &json), (SERVER_MODULE, fixture::SOURCE)]);
    let mut corrupt = original.clone();
    let local = fixture::records(&corrupt, b"PK\x03\x04")[1];
    let data = fixture::data_offset(&corrupt, local);
    corrupt[data] ^= 1;
    for bytes in [
        corrupt.as_slice(),
        &original[..original.len() - 7],
        b"",
        b"not a ZIP",
    ] {
        assert_eq!(
            error(bytes, InspectionLimits::DEFAULT).code(),
            "invalid_archive"
        );
    }
}

#[test]
fn legacy_packer_still_ignores_source_modules_byte_for_byte() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("manifest.json"),
        serde_json::to_vec(&common::manifest("legacy", "content")).unwrap(),
    )
    .unwrap();
    let before = dnd_plugin::pack_directory(dir.path()).unwrap();
    std::fs::create_dir(dir.path().join("modules")).unwrap();
    std::fs::write(dir.path().join(SERVER_MODULE), fixture::SOURCE).unwrap();
    std::fs::write(dir.path().join(CLIENT_MODULE), b"client").unwrap();
    let after = dnd_plugin::pack_directory(dir.path()).unwrap();
    assert_eq!(before, after);
    assert!(dnd_plugin::read_package(&after, PackageLimits::DEFAULT).is_ok());
}
