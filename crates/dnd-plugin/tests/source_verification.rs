//! Hash/signature inspection is separate from index origin, eligibility and execution grants.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::collections::BTreeMap;

use common::inspection as fixture;
use dnd_plugin::catalog::{Catalog, CatalogEntry, read_index};
use dnd_plugin::inspection::{InspectionLimits, SERVER_MODULE, inspect_executable_package};
use dnd_plugin::{PluginKind, hex_sha256, semver, signature};
use ring::signature::{Ed25519KeyPair, KeyPair as _};
use serde_json::json;

fn key(seed: u8) -> Ed25519KeyPair {
    // Public test material only; no key files, registry or production trust configuration.
    Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).unwrap()
}

fn entry(bytes: &[u8], pair: &Ed25519KeyPair, id: &str, version: &str) -> CatalogEntry {
    let sha256 = hex_sha256(bytes);
    let signed = signature::encode_hex(
        pair.sign(&signature::plugin_transcript(id, version, &sha256))
            .as_ref(),
    );
    CatalogEntry {
        id: id.to_owned(),
        version: semver::Version::parse(version).unwrap(),
        kind: PluginKind::Content,
        license: "CC-BY-4.0".to_owned(),
        app_compat: semver::VersionReq::parse("^0.1").unwrap(),
        sha256,
        archive_url: "https://invalid.example/source.dndplugin".to_owned(),
        signature: signed,
        revoked: false,
        dependencies: BTreeMap::new(),
    }
}

fn source_entry(bytes: &[u8], pair: &Ed25519KeyPair) -> CatalogEntry {
    entry(bytes, pair, "source-plugin", "1.0.0")
}

fn signed_index(entry: &CatalogEntry, pair: &Ed25519KeyPair) -> (Vec<u8>, String) {
    let bytes = serde_json::to_vec(&json!({
        "format": 1, "key_id": "a-label-not-a-key-registry", "generated_at": "2026-12-04T00:00:00Z",
        "plugins": [{"id":entry.id,"version":entry.version,"kind":entry.kind,"license":entry.license,
            "app_compat":entry.app_compat,"sha256":entry.sha256,"archive_url":entry.archive_url,
            "signature":entry.signature,"revoked":entry.revoked,"dependencies":entry.dependencies}]
    })).unwrap();
    let signature = signature::encode_hex(pair.sign(&signature::index_transcript(&bytes)).as_ref());
    (bytes, signature)
}

#[test]
fn valid_signatures_keep_original_sources_hashes_and_real_format() {
    let pair = key(7);
    for package in [fixture::package(), fixture::with_client()] {
        let source = "\u{feff}// signed Пример\r\nwhile (true) {}\r\n{ invalid JS";
        let bytes = package.file(SERVER_MODULE, source.as_bytes()).build();
        let entry = source_entry(&bytes, &pair);
        let inspected = entry
            .verify_source_package(
                &bytes,
                pair.public_key().as_ref(),
                InspectionLimits::DEFAULT,
            )
            .unwrap();
        assert_eq!(
            inspected,
            inspect_executable_package(&bytes, InspectionLimits::DEFAULT).unwrap()
        );
        assert_eq!(inspected.sha256, hex_sha256(&bytes));
        assert_eq!(inspected.manifest.metadata.format, 3);
        assert_eq!(inspected.server.source.as_bytes(), source.as_bytes());
        assert_eq!(inspected.server.sha256, hex_sha256(source.as_bytes()));
    }
}

#[test]
fn bad_hash_wins_over_signature_key_and_archive_errors() {
    let pair = key(7);
    let bytes = b"not a ZIP";
    let mut entry = source_entry(bytes, &pair);
    entry.sha256 = "a".repeat(64);
    entry.signature = "bad signature".to_owned();
    let err = entry
        .verify_source_package(bytes, &[], InspectionLimits::DEFAULT)
        .unwrap_err();
    assert_eq!(err.code(), "hash_mismatch");
    assert!(err.to_string().contains(&entry.archive_url));
}

#[test]
fn matching_hash_with_bad_signature_or_key_never_reaches_zip_parsing() {
    let pair = key(7);
    let other = key(8);
    let bytes = b"not a ZIP";
    let entry = source_entry(bytes, &pair);
    for signature in [
        "".to_owned(),
        "zz".to_owned(),
        "0".repeat(127),
        "0".repeat(128),
    ] {
        let mut bad = entry.clone();
        bad.signature = signature;
        assert_eq!(
            bad.verify_source_package(bytes, pair.public_key().as_ref(), InspectionLimits::DEFAULT)
                .unwrap_err()
                .code(),
            "signature_invalid"
        );
    }
    for public in [
        Vec::new(),
        vec![0; 31],
        vec![0; 33],
        other.public_key().as_ref().to_vec(),
    ] {
        assert_eq!(
            entry
                .verify_source_package(bytes, &public, InspectionLimits::DEFAULT)
                .unwrap_err()
                .code(),
            "signature_invalid"
        );
    }
}

#[test]
fn signature_precedes_identity_and_kind_mismatches() {
    let pair = key(7);
    let bytes = fixture::package().build();
    let signed = source_entry(&bytes, &pair);

    // id and version are bound by the signature, so changing either breaks crypto.
    let mut other_id = signed.clone();
    other_id.id = "another-plugin".to_owned();
    let mut other_version = signed.clone();
    other_version.version = semver::Version::parse("2.0.0").unwrap();
    // kind is not signed: only a bad signature can make crypto reject it first.
    let mut other_kind = signed.clone();
    other_kind.kind = PluginKind::Theme;
    other_kind.signature = "0".repeat(128);

    for entry in [other_id, other_version, other_kind] {
        let err = entry
            .verify_source_package(
                &bytes,
                pair.public_key().as_ref(),
                InspectionLimits::DEFAULT,
            )
            .unwrap_err();
        assert_eq!(err.code(), "signature_invalid");
    }
}

#[test]
fn a_correct_signature_does_not_make_garbage_a_valid_archive() {
    let pair = key(7);
    let bytes = b"not a ZIP";
    let entry = source_entry(bytes, &pair);
    assert_eq!(
        entry
            .verify_source_package(bytes, pair.public_key().as_ref(), InspectionLimits::DEFAULT)
            .unwrap_err()
            .code(),
        "invalid_archive"
    );
}

#[test]
fn changing_and_rehashing_a_package_still_requires_a_new_signature() {
    let pair = key(7);
    let original = fixture::package().build();
    let mut entry = source_entry(&original, &pair);
    let changed = fixture::package()
        .file(SERVER_MODULE, b"different source".as_slice())
        .build();
    assert!(inspect_executable_package(&changed, InspectionLimits::DEFAULT).is_ok());
    assert_eq!(
        entry
            .verify_source_package(
                &changed,
                pair.public_key().as_ref(),
                InspectionLimits::DEFAULT
            )
            .unwrap_err()
            .code(),
        "hash_mismatch"
    );
    entry.sha256 = hex_sha256(&changed);
    assert_eq!(
        entry
            .verify_source_package(
                &changed,
                pair.public_key().as_ref(),
                InspectionLimits::DEFAULT
            )
            .unwrap_err()
            .code(),
        "signature_invalid"
    );
}

#[test]
fn index_domain_or_another_identity_signature_cannot_attest_a_source_package() {
    let pair = key(7);
    let bytes = fixture::package().build();
    let original = source_entry(&bytes, &pair);
    for transcript in [
        signature::index_transcript(&bytes),
        signature::plugin_transcript("other", "1.0.0", &original.sha256),
    ] {
        let mut entry = original.clone();
        entry.signature = signature::encode_hex(pair.sign(&transcript).as_ref());
        assert_eq!(
            entry
                .verify_source_package(
                    &bytes,
                    pair.public_key().as_ref(),
                    InspectionLimits::DEFAULT
                )
                .unwrap_err()
                .code(),
            "signature_invalid"
        );
    }
}

#[test]
fn correctly_resigned_entry_identity_must_match_the_actual_manifest() {
    let pair = key(7);
    let bytes = fixture::package().build();
    for (id, version) in [("other", "1.0.0"), ("source-plugin", "2.0.0")] {
        let entry = entry(&bytes, &pair, id, version);
        signature::verify_plugin(
            pair.public_key().as_ref(),
            id,
            version,
            &entry.sha256,
            &entry.signature,
        )
        .unwrap();
        let err = entry
            .verify_source_package(
                &bytes,
                pair.public_key().as_ref(),
                InspectionLimits::DEFAULT,
            )
            .unwrap_err();
        assert_eq!(err.code(), "invalid_manifest");
        assert!(err.to_string().contains("the index lists"));
        assert!(
            err.to_string()
                .contains("the package says source-plugin 1.0.0")
        );
    }
}

#[test]
fn source_kind_check_does_not_tighten_the_legacy_verifier() {
    let pair = key(7);
    let bytes = fixture::package().build();
    let mut source = source_entry(&bytes, &pair);
    source.kind = PluginKind::Theme;
    let err = source
        .verify_source_package(
            &bytes,
            pair.public_key().as_ref(),
            InspectionLimits::DEFAULT,
        )
        .unwrap_err();
    assert_eq!(err.code(), "invalid_manifest");
    assert!(err.to_string().contains("kind theme"));
    let legacy = common::Package::new()
        .json("manifest.json", &common::manifest("legacy", "content"))
        .build();
    let mut entry = entry(&legacy, &pair, "legacy", "1.0.0");
    entry.kind = PluginKind::Theme;
    assert!(
        entry
            .verify_package(&legacy, pair.public_key().as_ref())
            .is_ok()
    );
}

#[test]
fn new_compressed_cap_precedes_crypto_and_handles_exact_zero_and_maximum() {
    let pair = key(7);
    let bytes = fixture::package().build();
    let entry = source_entry(&bytes, &pair);
    let mut limits = InspectionLimits::DEFAULT;
    limits.package.max_package_bytes = bytes.len() as u64;
    assert!(
        entry
            .verify_source_package(&bytes, pair.public_key().as_ref(), limits)
            .is_ok()
    );
    limits.package.max_package_bytes -= 1;
    assert_eq!(
        entry
            .verify_source_package(&bytes, &[], limits)
            .unwrap_err()
            .code(),
        "too_large"
    );
    limits.package.max_package_bytes = 0;
    assert_eq!(
        entry
            .verify_source_package(b"invalid", &[], limits)
            .unwrap_err()
            .code(),
        "too_large"
    );
    let empty = source_entry(b"", &pair);
    assert_eq!(
        empty
            .verify_source_package(b"", pair.public_key().as_ref(), limits)
            .unwrap_err()
            .code(),
        "invalid_archive"
    );
    limits.package.max_package_bytes = u64::MAX;
    assert!(
        entry
            .verify_source_package(&bytes, pair.public_key().as_ref(), limits)
            .is_ok()
    );
}

#[test]
fn downstream_budgets_are_enforced_after_the_signature() {
    let pair = key(7);
    let bytes = fixture::package().build();
    let entry = source_entry(&bytes, &pair);
    for limits in [
        InspectionLimits {
            max_source_bytes: 0,
            ..InspectionLimits::DEFAULT
        },
        InspectionLimits {
            package: dnd_plugin::PackageLimits {
                max_json_bytes: 0,
                ..dnd_plugin::PackageLimits::DEFAULT
            },
            ..InspectionLimits::DEFAULT
        },
        InspectionLimits {
            package: dnd_plugin::PackageLimits {
                max_total_bytes: 0,
                ..dnd_plugin::PackageLimits::DEFAULT
            },
            ..InspectionLimits::DEFAULT
        },
        InspectionLimits {
            package: dnd_plugin::PackageLimits {
                max_entries: 1,
                ..dnd_plugin::PackageLimits::DEFAULT
            },
            ..InspectionLimits::DEFAULT
        },
    ] {
        assert_eq!(
            entry
                .verify_source_package(&bytes, pair.public_key().as_ref(), limits)
                .unwrap_err()
                .code(),
            "too_large"
        );
        let mut bad = entry.clone();
        bad.signature = "0".repeat(128);
        assert_eq!(
            bad.verify_source_package(&bytes, pair.public_key().as_ref(), limits)
                .unwrap_err()
                .code(),
            "signature_invalid"
        );
    }
}

#[test]
fn signatures_do_not_skip_permissions_schema_or_utf8_validation() {
    let pair = key(7);
    let mut manifest = fixture::manifest();
    manifest["permissions"]["storage"] = json!(["campaign"]);
    for (bytes, code) in [
        (
            fixture::package().json("manifest.json", &manifest).build(),
            "invalid_manifest",
        ),
        (
            fixture::package().file(SERVER_MODULE, vec![0xff]).build(),
            "invalid_document",
        ),
    ] {
        let entry = source_entry(&bytes, &pair);
        assert_eq!(
            entry
                .verify_source_package(
                    &bytes,
                    pair.public_key().as_ref(),
                    InspectionLimits::DEFAULT
                )
                .unwrap_err()
                .code(),
            code
        );
    }
}

#[test]
fn revoked_diagnostics_do_not_undo_installation_eligibility_checks() {
    let pair = key(7);
    let bytes = fixture::package().build();
    let mut entry = source_entry(&bytes, &pair);
    entry.revoked = true;
    assert!(
        entry
            .verify_source_package(
                &bytes,
                pair.public_key().as_ref(),
                InspectionLimits::DEFAULT
            )
            .is_ok()
    );
    let catalog = Catalog {
        key_id: "not-a-registry".to_owned(),
        generated_at: String::new(),
        plugins: vec![entry.clone()],
    };
    assert!(catalog.installable(&entry.id, &entry.version).is_err());
    assert!(
        catalog
            .newest(&entry.id, &semver::Version::new(0, 1, 0))
            .is_none()
    );
    assert_eq!(catalog.revoked(&entry.id).len(), 1);
}

#[test]
fn other_catalog_metadata_is_not_equality_or_compatibility_authority() {
    let pair = key(7);
    let bytes = fixture::package().build();
    let mut entry = source_entry(&bytes, &pair);
    entry.license = "different license".to_owned();
    entry.app_compat = semver::VersionReq::parse("^99").unwrap();
    entry
        .dependencies
        .insert("not-installed".to_owned(), "^99".to_owned());
    let inspected = entry
        .verify_source_package(
            &bytes,
            pair.public_key().as_ref(),
            InspectionLimits::DEFAULT,
        )
        .unwrap();
    assert_eq!(inspected.manifest.metadata.license, "CC-BY-4.0");
    assert_eq!(
        inspected.manifest.metadata.app_compat,
        semver::VersionReq::parse("^0.1").unwrap()
    );
    assert!(inspected.manifest.metadata.dependencies.is_empty());
}

#[test]
fn cryptographic_inspection_does_not_merge_source_and_legacy_admission() {
    let pair = key(7);
    for format in [1, 2] {
        let mut manifest = common::manifest("legacy", "content");
        manifest["format"] = json!(format);
        let bytes = common::Package::new()
            .json("manifest.json", &manifest)
            .build();
        let mut entry = entry(&bytes, &pair, "legacy", "1.0.0");
        entry.revoked = true;
        assert!(
            entry
                .verify_package(&bytes, pair.public_key().as_ref())
                .is_ok()
        );
        assert_eq!(
            entry
                .verify_source_package(
                    &bytes,
                    pair.public_key().as_ref(),
                    InspectionLimits::DEFAULT
                )
                .unwrap_err()
                .code(),
            "unsupported_format"
        );
    }
    let bytes = fixture::package().build();
    let entry = source_entry(&bytes, &pair);
    assert_eq!(
        entry
            .verify_package(&bytes, pair.public_key().as_ref())
            .unwrap_err()
            .code(),
        "unexpected_file"
    );
}

#[test]
fn a_verified_index_can_select_and_inspect_source_without_legacy_install_admission() {
    let pair = key(7);
    let bytes = fixture::with_client().build();
    let entry = source_entry(&bytes, &pair);
    let (index, sig) = signed_index(&entry, &pair);
    let catalog = read_index(&index, pair.public_key().as_ref(), &sig).unwrap();
    let selected = catalog.installable(&entry.id, &entry.version).unwrap();
    let inspected = selected
        .verify_source_package(
            &bytes,
            pair.public_key().as_ref(),
            InspectionLimits::DEFAULT,
        )
        .unwrap();
    assert_eq!(inspected.sha256, entry.sha256);
    assert!(inspected.client.is_some());
    assert_eq!(
        selected
            .verify_package(&bytes, pair.public_key().as_ref())
            .unwrap_err()
            .code(),
        "unexpected_file"
    );
}

#[test]
fn changed_index_wrong_index_key_and_wrong_package_key_are_separate_failures() {
    let pair = key(7);
    let other = key(8);
    let bytes = fixture::package().build();
    let entry = source_entry(&bytes, &pair);
    let (index, sig) = signed_index(&entry, &pair);
    assert_eq!(
        read_index(b"{invalid JSON", pair.public_key().as_ref(), &sig)
            .unwrap_err()
            .code(),
        "signature_invalid"
    );
    assert_eq!(
        read_index(&index, other.public_key().as_ref(), &sig)
            .unwrap_err()
            .code(),
        "signature_invalid"
    );
    let catalog = read_index(&index, pair.public_key().as_ref(), &sig).unwrap();
    let selected = catalog.installable(&entry.id, &entry.version).unwrap();
    assert_eq!(
        selected
            .verify_source_package(
                &bytes,
                other.public_key().as_ref(),
                InspectionLimits::DEFAULT
            )
            .unwrap_err()
            .code(),
        "signature_invalid"
    );
}
