//! Source-profile packing through the public command, without installing or evaluating JS.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use serde_json::{Value, json};
use std::path::PathBuf;
use std::process::Command;

fn tool() -> Command {
    Command::new(env!("CARGO_BIN_EXE_plugin-tool"))
}
fn source_tree() -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("artifact");
    std::fs::create_dir_all(dir.join("modules")).unwrap();
    let manifest = json!({"format":3,"id":"pack-source","name":{"en":"Source","ru":"Исходник"},"version":"1.0.0","kind":"content","authors":["Example"],"license":"MIT","app_compat":"*","dependencies":{},"apiVersion":1,"permissions":{"network":[],"storage":[],"rpc":[]},"entrypoints":{"server":"modules/server.js"}});
    std::fs::write(
        dir.join("manifest.json"),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
    std::fs::write(
        dir.join("modules/server.js"),
        b"\xef\xbb\xbfwhile (true) {}\r\n",
    )
    .unwrap();
    (temp, dir)
}

#[test]
fn source_command_produces_an_inspectable_archive_without_evaluating_it() {
    let (temp, dir) = source_tree();
    let out = temp.path().join("source.dndplugin");
    let result = tool()
        .arg("pack-source")
        .arg(&dir)
        .arg("-o")
        .arg(&out)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let summary: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(summary["executed"], false);
    assert_eq!(summary["trust_verified"], false);
    assert_eq!(summary["output_path"], out.to_string_lossy().as_ref());
    let inspected = tool().arg("inspect-source").arg(&out).output().unwrap();
    assert!(inspected.status.success());
    let mut packed = summary;
    packed.as_object_mut().unwrap().remove("output_path");
    assert_eq!(
        packed,
        serde_json::from_slice::<Value>(&inspected.stdout).unwrap()
    );
}

#[test]
fn command_bytes_match_the_library_and_are_reproducible() {
    let (temp, dir) = source_tree();
    let (_, expected) = dnd_plugin::inspection::pack_executable_directory(
        &dir,
        dnd_plugin::inspection::InspectionLimits::DEFAULT,
    )
    .unwrap();
    for name in ["one", "two"] {
        let out = temp.path().join(name);
        let result = tool()
            .args(["pack-source"])
            .arg(&dir)
            .arg("--out")
            .arg(&out)
            .output()
            .unwrap();
        assert!(result.status.success());
        assert_eq!(std::fs::read(out).unwrap(), expected);
    }
}

#[test]
fn existing_output_is_never_overwritten_and_invalid_input_creates_no_output() {
    let (temp, dir) = source_tree();
    let out = temp.path().join("existing");
    std::fs::write(&out, b"keep").unwrap();
    let result = tool()
        .arg("pack-source")
        .arg(&dir)
        .arg("-o")
        .arg(&out)
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert_eq!(std::fs::read(&out).unwrap(), b"keep");
    std::fs::write(dir.join("manifest.json"), b"invalid").unwrap();
    for path in [&out, &temp.path().join("absent")] {
        let result = tool()
            .arg("pack-source")
            .arg(&dir)
            .arg("-o")
            .arg(path)
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
    }
    assert_eq!(std::fs::read(&out).unwrap(), b"keep");
    assert!(!temp.path().join("absent").exists());
}

#[test]
fn default_output_is_outside_the_strict_tree_even_for_dot() {
    let (temp, dir) = source_tree();
    let result = tool()
        .current_dir(&dir)
        .args(["pack-source", "."])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let out = temp.path().join("pack-source-1.0.0.dndplugin");
    assert!(out.exists());
    assert!(!dir.join(out.file_name().unwrap()).exists());
    let before = std::fs::read(&out).unwrap();
    let result = tool()
        .current_dir(&dir)
        .args(["pack-source", "."])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert_eq!(std::fs::read(out).unwrap(), before);
}

#[test]
fn usage_errors_leave_stdout_empty() {
    for args in [
        vec!["pack-source"],
        vec!["pack-source", "a", "b"],
        vec!["pack-source", "-o"],
    ] {
        let result = tool().args(args).output().unwrap();
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
    }
}

#[test]
#[cfg(unix)]
fn source_root_and_output_symlinks_are_not_followed() {
    use std::os::unix::fs::symlink;
    let (temp, dir) = source_tree();
    let link = temp.path().join("link");
    symlink(&dir, &link).unwrap();
    let out = temp.path().join("no-output");
    let result = tool()
        .arg("pack-source")
        .arg(link.join("."))
        .arg("-o")
        .arg(&out)
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert!(!out.exists());
    let target = temp.path().join("target");
    std::fs::write(&target, b"keep").unwrap();
    symlink(&target, &out).unwrap();
    let result = tool()
        .arg("pack-source")
        .arg(&dir)
        .arg("-o")
        .arg(&out)
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert_eq!(std::fs::read(target).unwrap(), b"keep");
}
