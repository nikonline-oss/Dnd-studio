//! Detached authoring signatures are verified through the existing library, without execution.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::process::{Command, Output};

use dnd_plugin::inspection::{InspectionLimits, inspect_executable_package};
use ring::signature::{Ed25519KeyPair, KeyPair as _};
use serde_json::Value;

mod common;

const SERVER: &[u8] = include_bytes!("fixtures/source-server.dndplugin");
const CLIENT: &[u8] = include_bytes!("fixtures/source-client.dndplugin");

fn tool() -> Command {
    Command::new(env!("CARGO_BIN_EXE_plugin-tool"))
}

fn key_file(path: &Path) -> Ed25519KeyPair {
    let document = Ed25519KeyPair::generate_pkcs8(&ring::rand::SystemRandom::new()).unwrap();
    std::fs::write(path, document.as_ref()).unwrap();
    Ed25519KeyPair::from_pkcs8(document.as_ref()).unwrap()
}

fn sign(key: &Path, package: &Path) -> Output {
    tool()
        .args(["sign-source", "--key"])
        .arg(key)
        .arg("--package")
        .arg(package)
        .output()
        .unwrap()
}

fn record(output: Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(text.lines().count(), 1);
    assert!(text.ends_with('\n'));
    assert!(!text.contains("SOURCE_SERVER_SENTINEL"));
    assert!(!text.contains("SOURCE_CLIENT_SENTINEL"));
    let value: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value.as_object().unwrap().len(), 4);
    value
}

fn entry(value: &Value, bytes: &[u8]) -> dnd_plugin::catalog::CatalogEntry {
    let metadata = inspect_executable_package(bytes, InspectionLimits::DEFAULT)
        .unwrap()
        .manifest
        .metadata;
    dnd_plugin::catalog::CatalogEntry {
        id: value["id"].as_str().unwrap().to_owned(),
        version: value["version"].as_str().unwrap().parse().unwrap(),
        kind: metadata.kind,
        license: metadata.license,
        app_compat: metadata.app_compat,
        sha256: value["sha256"].as_str().unwrap().to_owned(),
        signature: value["signature"].as_str().unwrap().to_owned(),
        archive_url: "https://invalid.example/source.dndplugin".to_owned(),
        revoked: false,
        dependencies: metadata
            .dependencies
            .into_iter()
            .map(|(id, requirement)| (id, requirement.to_string()))
            .collect(),
    }
}

fn failure(output: Output) -> String {
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(!text.contains("SOURCE_SERVER_SENTINEL"));
    assert!(!text.contains("SOURCE_CLIENT_SENTINEL"));
    assert!(!text.contains("PRIVATE_KEY_SENTINEL"));
    text
}

#[test]
fn server_and_client_signatures_cover_exact_archives_and_preserve_inputs() {
    let dir = tempfile::tempdir().unwrap();
    let key = dir.path().join("ключ с пробелами.pkcs8");
    let pair = key_file(&key);
    let private = std::fs::read(&key).unwrap();
    let package = dir.path().join("исходник.dndplugin");
    for bytes in [SERVER, CLIENT] {
        std::fs::write(&package, bytes).unwrap();
        let output = sign(&key, &package);
        let first = output.stdout.clone();
        let value = record(output);
        assert_eq!(sign(&key, &package).stdout, first);
        let inspected = inspect_executable_package(bytes, InspectionLimits::DEFAULT).unwrap();
        assert_eq!(value["id"], inspected.manifest.metadata.id);
        assert_eq!(
            value["version"],
            inspected.manifest.metadata.version.to_string()
        );
        assert_eq!(value["sha256"], dnd_plugin::hex_sha256(bytes));
        let signature = value["signature"].as_str().unwrap();
        assert_eq!(signature.len(), 128);
        assert!(
            signature
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        );
        dnd_plugin::signature::verify_plugin(
            pair.public_key().as_ref(),
            value["id"].as_str().unwrap(),
            value["version"].as_str().unwrap(),
            value["sha256"].as_str().unwrap(),
            signature,
        )
        .unwrap();
        assert_eq!(std::fs::read(&package).unwrap(), bytes);
        assert_eq!(std::fs::read(&key).unwrap(), private);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    }
}

#[test]
fn signatures_verify_through_source_catalog_api_and_bind_key_identity_version_and_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let key = dir.path().join("key.pkcs8");
    let pair = key_file(&key);
    let other = key_file(&dir.path().join("other.pkcs8"));
    let package = dir.path().join("source.dndplugin");
    std::fs::write(&package, CLIENT).unwrap();
    let value = record(sign(&key, &package));
    let entry = entry(&value, CLIENT);
    let inspected = entry
        .verify_source_package(
            CLIENT,
            pair.public_key().as_ref(),
            InspectionLimits::DEFAULT,
        )
        .unwrap();
    assert_eq!(
        inspected,
        inspect_executable_package(CLIENT, InspectionLimits::DEFAULT).unwrap()
    );
    assert!(
        entry
            .verify_package(CLIENT, pair.public_key().as_ref())
            .is_err()
    );
    assert!(
        entry
            .verify_source_package(
                CLIENT,
                other.public_key().as_ref(),
                InspectionLimits::DEFAULT
            )
            .is_err()
    );
    for field in ["id", "version", "sha256"] {
        let mut changed = entry.clone();
        match field {
            "id" => changed.id = "another-plugin".to_owned(),
            "version" => changed.version = "9.0.0".parse().unwrap(),
            _ => changed.sha256 = "f".repeat(64),
        }
        assert!(
            changed
                .verify_source_package(
                    CLIENT,
                    pair.public_key().as_ref(),
                    InspectionLimits::DEFAULT
                )
                .is_err()
        );
    }
    let mut changed_bytes = CLIENT.to_vec();
    changed_bytes.push(0);
    assert_eq!(
        entry
            .verify_source_package(
                &changed_bytes,
                pair.public_key().as_ref(),
                InspectionLimits::DEFAULT
            )
            .unwrap_err()
            .code(),
        "hash_mismatch"
    );
}

#[test]
fn packing_then_signing_then_verification_preserves_opaque_source() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("artifact");
    std::fs::create_dir_all(source.join("modules")).unwrap();
    std::fs::write(
        source.join("manifest.json"),
        serde_json::to_vec(&common::manifest()).unwrap(),
    )
    .unwrap();
    let script = "\u{feff}/* SOURCE_SERVER_SENTINEL */\r\nwhile(true) { invalid JS: Пример\r\n";
    std::fs::write(source.join("modules/server.js"), script).unwrap();
    let package = dir.path().join("source.dndplugin");
    let packed = tool()
        .arg("pack-source")
        .arg(&source)
        .arg("-o")
        .arg(&package)
        .output()
        .unwrap();
    assert!(
        packed.status.success(),
        "{}",
        String::from_utf8_lossy(&packed.stderr)
    );
    let bytes = std::fs::read(&package).unwrap();
    let key = dir.path().join("key.pkcs8");
    let pair = key_file(&key);
    let value = record(sign(&key, &package));
    assert_eq!(
        value["sha256"],
        serde_json::from_slice::<Value>(&packed.stdout).unwrap()["sha256"]
    );
    let inspected = entry(&value, &bytes)
        .verify_source_package(
            &bytes,
            pair.public_key().as_ref(),
            InspectionLimits::DEFAULT,
        )
        .unwrap();
    assert_eq!(inspected.server.source, script);
    assert_eq!(std::fs::read(&package).unwrap(), bytes);
}

#[test]
fn structural_errors_are_rejected_before_any_signature_record() {
    let dir = tempfile::tempdir().unwrap();
    let key = dir.path().join("key.pkcs8");
    let pair = key_file(&key);
    let path = dir.path().join("source.dndplugin");
    let good = serde_json::to_vec(&common::manifest()).unwrap();
    let source = b"/* SOURCE_SERVER_SENTINEL */ while(true) { invalid JS";
    let positive = common::stored(&[("manifest.json", &good), ("modules/server.js", source)]);
    // The very same container builder must pass before testing malformed structural content.
    std::fs::write(&path, &positive).unwrap();
    let signed = record(sign(&key, &path));
    entry(&signed, &positive)
        .verify_source_package(
            &positive,
            pair.public_key().as_ref(),
            InspectionLimits::DEFAULT,
        )
        .unwrap();
    let mut cases = Vec::new();
    for (field, value) in [
        ("apiVersion", serde_json::json!(99)),
        ("kind", serde_json::json!("theme")),
        (
            "permissions",
            serde_json::json!({"network":["https://example.org"],"storage":[],"rpc":[]}),
        ),
    ] {
        let mut manifest = common::manifest();
        manifest[field] = value;
        cases.push((
            common::stored(&[
                ("manifest.json", &serde_json::to_vec(&manifest).unwrap()),
                ("modules/server.js", source),
            ]),
            "invalid_manifest",
        ));
    }
    let duplicate = String::from_utf8(good.clone())
        .unwrap()
        .replacen('{', "{\"apiVersion\":1,", 1);
    cases.push((
        common::stored(&[
            ("manifest.json", duplicate.as_bytes()),
            ("modules/server.js", source),
        ]),
        "invalid_manifest",
    ));
    cases.push((
        common::stored(&[("manifest.json", &good), ("modules/server.js", &[0xff])]),
        "invalid_document",
    ));
    cases.push((
        common::stored(&[
            ("manifest.json", &good),
            ("modules/server.js", source),
            ("README.md", b"extra"),
        ]),
        "unexpected_file",
    ));
    let mut future = common::manifest();
    future["format"] = serde_json::json!(4);
    cases.push((
        common::stored(&[
            ("manifest.json", &serde_json::to_vec(&future).unwrap()),
            ("modules/server.js", source),
        ]),
        "unsupported_format",
    ));
    for (bytes, code) in cases {
        let error = inspect_executable_package(&bytes, InspectionLimits::DEFAULT).unwrap_err();
        assert_eq!(error.code(), code, "{error}");
        std::fs::write(&path, &bytes).unwrap();
        assert!(failure(sign(&key, &path)).contains(&error.to_string()));
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
}

#[test]
fn bad_key_file_paths_legacy_formats_and_oversize_fail_without_stdout_or_writes() {
    let dir = tempfile::tempdir().unwrap();
    let key = dir.path().join("key.pkcs8");
    key_file(&key);
    let saved_key = std::fs::read(&key).unwrap();
    let package = dir.path().join("source.dndplugin");
    std::fs::write(&package, SERVER).unwrap();
    let missing = dir.path().join("missing");
    let badkey = dir.path().join("invalid.pkcs8");
    std::fs::write(&badkey, b"PRIVATE_KEY_SENTINEL").unwrap();
    for key in [&missing, &badkey, &dir.path().to_owned()] {
        failure(sign(key, &package));
    }
    let badzip = dir.path().join("bad.dndplugin");
    std::fs::write(&badzip, b"not zip").unwrap();
    let huge = dir.path().join("huge.dndplugin");
    let cap = InspectionLimits::DEFAULT.package.max_package_bytes;
    std::fs::File::create(&huge)
        .unwrap()
        .set_len(cap + 1)
        .unwrap();
    for path in [&missing, &badzip, &huge, &dir.path().to_owned()] {
        let diagnostic = failure(sign(&key, path));
        assert!(diagnostic.contains("inspecting"));
        if path == &huge {
            assert!(diagnostic.contains("too large"));
        }
    }
    for format in [1, 2] {
        let artifact = dir.path().join(format!("legacy{format}"));
        std::fs::create_dir(&artifact).unwrap();
        let mut manifest = common::manifest();
        let object = manifest.as_object_mut().unwrap();
        for field in ["apiVersion", "permissions", "entrypoints"] {
            object.remove(field);
        }
        manifest["format"] = serde_json::json!(format);
        std::fs::write(
            artifact.join("manifest.json"),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
        let bytes = dnd_plugin::pack_directory(&artifact).unwrap();
        let path = dir.path().join(format!("legacy{format}.dndplugin"));
        std::fs::write(&path, &bytes).unwrap();
        assert!(
            tool()
                .arg("sign")
                .arg("--key")
                .arg(&key)
                .arg("--package")
                .arg(&path)
                .output()
                .unwrap()
                .status
                .success()
        );
        assert!(failure(sign(&key, &path)).contains("not supported"));
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }
    assert_eq!(std::fs::metadata(&huge).unwrap().len(), cap + 1);
    assert_eq!(std::fs::read(&package).unwrap(), SERVER);
    assert_eq!(std::fs::read(&key).unwrap(), saved_key);
    assert_eq!(std::fs::read(&badkey).unwrap(), b"PRIVATE_KEY_SENTINEL");
}

#[test]
fn signing_argument_grammar_and_error_precedence_are_shared() {
    let dir = tempfile::tempdir().unwrap();
    let key = dir.path().join("key.pkcs8");
    key_file(&key);
    let package = dir.path().join("source.dndplugin");
    std::fs::write(&package, SERVER).unwrap();
    let key = key.to_str().unwrap();
    let package = package.to_str().unwrap();
    for command in ["sign", "sign-source"] {
        for (args, expected) in [
            (vec![], format!("{command} needs --key <pkcs8>")),
            (
                vec!["--package", package],
                format!("{command} needs --key <pkcs8>"),
            ),
            (
                vec!["--key", key],
                format!("{command} needs --package <file.dndplugin>"),
            ),
            (vec!["--key", "missing"], "reading missing".to_owned()),
            (vec!["--key"], "--key needs a file after it".to_owned()),
            (
                vec!["--package"],
                "--package needs a file after it".to_owned(),
            ),
            (vec!["--key", "--package"], "reading --package".to_owned()),
            (
                vec!["--package", "--key"],
                format!("{command} needs --key <pkcs8>"),
            ),
            (
                vec!["--key", "missing", "--bad"],
                "unexpected argument".to_owned(),
            ),
            (
                vec!["--key", key, "--package", package, "extra"],
                "unexpected argument".to_owned(),
            ),
        ] {
            assert!(
                failure(tool().arg(command).args(args).output().unwrap()).contains(&expected),
                "{command}: {expected}"
            );
        }
    }
    let output = tool()
        .args([
            "sign-source",
            "--package",
            "missing",
            "--key",
            "missing",
            "--key",
            key,
            "--package",
            package,
        ])
        .output()
        .unwrap();
    record(output);
}

#[test]
fn help_lists_the_explicit_source_signing_command() {
    for args in [vec![], vec!["help"], vec!["--help"], vec!["-h"]] {
        let output = tool().args(args).output().unwrap();
        assert!(output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stdout)
                .contains("sign-source --key <pkcs8> --package <file>")
        );
    }
}
