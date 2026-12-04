//! The file command prints a bounded structural summary and never installs/executes source.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::process::{Command, Output};

use dnd_plugin::hex_sha256;
use serde_json::Value;

const SERVER: &[u8] = "\u{feff}/* SOURCE_SERVER_SENTINEL */\r\nwhile (true) {}\r\n".as_bytes();
const CLIENT: &[u8] = "/* SOURCE_CLIENT_SENTINEL */\r\n{ invalid JS: Пример\r\n".as_bytes();
const SERVER_ZIP: &[u8] = include_bytes!("fixtures/source-server.dndplugin");
const CLIENT_ZIP: &[u8] = include_bytes!("fixtures/source-client.dndplugin");

fn tool() -> Command {
    Command::new(env!("CARGO_BIN_EXE_plugin-tool"))
}
fn inspect(path: &Path) -> Output {
    tool().arg("inspect-source").arg(path).output().unwrap()
}

fn summary(output: Output) -> Value {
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
    serde_json::from_str(&text).unwrap()
}

#[test]
fn server_only_file_has_a_structural_summary_with_known_identity_and_exact_hashes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.dndplugin");
    std::fs::write(&path, SERVER_ZIP).unwrap();
    let value = summary(inspect(&path));
    assert_eq!(value.as_object().unwrap().len(), 11);
    assert_eq!(value["summary_format"], 1);
    assert_eq!(value["structural_only"], true);
    for field in ["install_supported", "executed", "trust_verified"] {
        assert_eq!(value[field], false, "{field}");
    }
    assert_eq!(value["package_format"], 3);
    assert_eq!(value["api_version"], 1);
    assert_eq!(value["id"], "cli-source-server");
    assert_eq!(value["version"], "1.0.0");
    assert_eq!(
        value["sha256"],
        "5e25b436f5a1b93c1288d22de3c8bac52b19c4bd24ece82fd9112f49bd6c0cca"
    );
    assert_eq!(
        value["modules"],
        serde_json::json!([{"path":"modules/server.js","bytes":SERVER.len(),"sha256":hex_sha256(SERVER)}])
    );
    assert_eq!(std::fs::read(&path).unwrap(), SERVER_ZIP);
}

#[test]
fn client_summary_counts_utf8_bytes_and_has_server_client_order() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("пакет с пробелами.dndplugin");
    std::fs::write(&path, CLIENT_ZIP).unwrap();
    let value = summary(inspect(&path));
    assert_eq!(value["id"], "cli-source-client");
    assert_eq!(
        value["sha256"],
        "444e6a018395baede89a1728041c55c0e8c5a7c28db3ae995f916a39422a93fb"
    );
    assert_eq!(
        value["modules"],
        serde_json::json!([
        {"path":"modules/server.js","bytes":SERVER.len(),"sha256":hex_sha256(SERVER)},
        {"path":"modules/client.js","bytes":CLIENT.len(),"sha256":hex_sha256(CLIENT)}])
    );
    assert!(CLIENT.len() > std::str::from_utf8(CLIENT).unwrap().chars().count());
    assert_eq!(std::fs::read(&path).unwrap(), CLIENT_ZIP);
}

#[test]
fn inspect_source_requires_exactly_one_path_and_never_partially_prints_summary() {
    for args in [
        vec!["inspect-source"],
        vec!["inspect-source", "a", "b"],
        vec!["inspect-source", "a", "--out", "b"],
    ] {
        let output = tool().args(args).output().unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("exactly one"));
    }
}

#[test]
fn missing_directory_and_invalid_archive_paths_fail_without_stdout_or_output_files() {
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("invalid.dndplugin");
    std::fs::write(&bad, b"not a zip").unwrap();
    for path in [dir.path().to_owned(), dir.path().join("missing"), bad] {
        let output = inspect(&path);
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("inspecting"));
    }
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn legacy_archives_still_validate_but_do_not_pass_source_inspection() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("legacy.dndplugin");
    for format in [1, 2] {
        // A stored package fixture is unnecessary: the existing legacy packer is the contract.
        let src = dir.path().join(format!("legacy{format}"));
        std::fs::create_dir(&src).unwrap();
        std::fs::write(src.join("manifest.json"),serde_json::to_vec(&serde_json::json!({"format":format,"id":"legacy","name":"Legacy","version":"1.0.0","kind":"content","authors":["test"],"license":"MIT","app_compat":"^0.1"})).unwrap()).unwrap();
        std::fs::write(&path, dnd_plugin::pack_directory(&src).unwrap()).unwrap();
        assert!(
            tool()
                .arg("validate")
                .arg(&path)
                .output()
                .unwrap()
                .status
                .success()
        );
        let output = inspect(&path);
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("not supported"));
    }
}

#[test]
fn old_validation_signing_and_indexing_do_not_admit_source_archives() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.dndplugin");
    std::fs::write(&path, SERVER_ZIP).unwrap();
    let output = tool().arg("validate").arg(&path).output().unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let key = dir.path().join("temporary.pkcs8");
    assert!(
        tool()
            .arg("keygen")
            .arg("-o")
            .arg(&key)
            .output()
            .unwrap()
            .status
            .success()
    );
    let output = tool()
        .args(["sign", "--key"])
        .arg(&key)
        .arg("--package")
        .arg(&path)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let out = dir.path().join("index.json");
    let output = tool()
        .args(["index", "--key"])
        .arg(&key)
        .args(["--base-url", "https://invalid.example/plugins", "--out"])
        .arg(&out)
        .arg(&path)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(!out.exists());
    assert!(!out.with_extension("sig").exists());
}

#[test]
fn all_help_entrypoints_list_the_explicit_source_command() {
    for args in [vec![], vec!["help"], vec!["--help"], vec!["-h"]] {
        let output = tool().args(args).output().unwrap();
        assert!(output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("inspect-source <file.dndplugin>")
        );
    }
}
