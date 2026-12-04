//! File ingress of the public inspector: byte identity, budgets and error propagation.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::inspection as fixture;
use dnd_plugin::inspection::*;
use dnd_plugin::{PackageLimits, hex_sha256};

#[test]
fn file_inspection_matches_bytes_for_server_and_client_without_modifying_input() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.dndplugin");
    for package in [fixture::package(), fixture::with_client()] {
        let package = package.file(
            SERVER_MODULE,
            "\u{feff}// Пример\r\nwhile (true) {}\r\n".as_bytes(),
        );
        let bytes = package.build();
        std::fs::write(&path, &bytes).unwrap();
        let inspected = inspect_executable_package_file(&path, InspectionLimits::DEFAULT).unwrap();
        assert_eq!(
            inspected,
            inspect_executable_package(&bytes, InspectionLimits::DEFAULT).unwrap()
        );
        assert_eq!(inspected.sha256, hex_sha256(&bytes));
        assert_eq!(
            inspected.server.source.as_bytes(),
            "\u{feff}// Пример\r\nwhile (true) {}\r\n".as_bytes()
        );
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }
}

#[test]
fn file_package_cap_is_exact_and_zero_rejects_before_archive_parse() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.dndplugin");
    let bytes = fixture::package().build();
    std::fs::write(&path, &bytes).unwrap();
    let mut limits = InspectionLimits::DEFAULT;
    limits.package.max_package_bytes = bytes.len() as u64;
    assert!(inspect_executable_package_file(&path, limits).is_ok());
    limits.package.max_package_bytes -= 1;
    assert_eq!(
        inspect_executable_package_file(&path, limits)
            .unwrap_err()
            .code(),
        "too_large"
    );
    std::fs::write(&path, b"not a ZIP").unwrap();
    limits.package.max_package_bytes = 0;
    assert_eq!(
        inspect_executable_package_file(&path, limits)
            .unwrap_err()
            .code(),
        "too_large"
    );
    limits.package.max_package_bytes = u64::MAX;
    assert_eq!(
        inspect_executable_package_file(&path, limits)
            .unwrap_err()
            .code(),
        "invalid_archive"
    );
    std::fs::write(&path, &bytes).unwrap();
    assert!(inspect_executable_package_file(&path, limits).is_ok());
}

#[test]
fn file_ingress_forwards_source_and_manifest_limits_and_utf8_errors() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.dndplugin");
    std::fs::write(&path, fixture::package().build()).unwrap();
    let mut limits = InspectionLimits::DEFAULT;
    limits.max_source_bytes = fixture::SOURCE.len() as u64 - 1;
    assert_eq!(
        inspect_executable_package_file(&path, limits)
            .unwrap_err()
            .code(),
        "too_large"
    );
    limits.max_source_bytes = u64::MAX;
    assert!(inspect_executable_package_file(&path, limits).is_ok());
    limits.package.max_json_bytes = 0;
    assert_eq!(
        inspect_executable_package_file(&path, limits)
            .unwrap_err()
            .code(),
        "too_large"
    );
    std::fs::write(
        &path,
        fixture::package().file(SERVER_MODULE, vec![0xff]).build(),
    )
    .unwrap();
    let err = inspect_executable_package_file(&path, InspectionLimits::DEFAULT).unwrap_err();
    assert_eq!(err.code(), "invalid_document");
    assert!(err.to_string().contains(SERVER_MODULE));
}

#[test]
fn missing_files_and_directories_are_io_errors_not_projects_to_pack() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        inspect_executable_package_file(&dir.path().join("missing"), InspectionLimits::DEFAULT)
            .unwrap_err()
            .code(),
        "io"
    );
    assert_eq!(
        inspect_executable_package_file(dir.path(), InspectionLimits::DEFAULT)
            .unwrap_err()
            .code(),
        "io"
    );
}

#[test]
fn file_api_preserves_the_two_admission_dialects() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("package.dndplugin");
    for format in [1, 2] {
        let mut manifest = common::manifest("legacy", "content");
        manifest["format"] = serde_json::json!(format);
        let bytes = common::Package::new()
            .json("manifest.json", &manifest)
            .build();
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(
            inspect_executable_package_file(&path, InspectionLimits::DEFAULT)
                .unwrap_err()
                .code(),
            "unsupported_format"
        );
        let (legacy, original) =
            dnd_plugin::read_package_file(&path, PackageLimits::DEFAULT).unwrap();
        assert_eq!(legacy.manifest.format, format);
        assert_eq!(original, bytes);
    }
    std::fs::write(&path, fixture::package().build()).unwrap();
    assert_eq!(
        dnd_plugin::read_package_file(&path, PackageLimits::DEFAULT)
            .unwrap_err()
            .code(),
        "unexpected_file"
    );
    assert!(inspect_executable_package_file(&path, InspectionLimits::DEFAULT).is_ok());
}
