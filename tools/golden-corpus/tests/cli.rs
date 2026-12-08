//! The CLI has to fail loudly: a corpus that reports success on corruption is worse than none.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures")
}

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_golden-corpus"))
}

#[test]
fn checking_a_corpus_passes_and_reports_every_fixture() {
    let output = binary().arg("check").arg(fixtures()).output().unwrap();
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("3 of 3 fixtures passed"), "{stdout}");
}

#[test]
fn a_tampered_copy_fails_with_a_non_zero_exit() {
    let dir = tempfile::tempdir().unwrap();
    let source = std::fs::read_to_string(fixtures().join("clock-and-meta.jsonl")).unwrap();
    let tampered = source.replace(
        "5a213e653c219700ddfe6a125ae0b2f46e1cb407eb0c7ec81d5c397ee5b322db",
        &"0".repeat(64),
    );
    let path = dir.path().join("tampered.jsonl");
    std::fs::write(&path, tampered).unwrap();

    let output = binary().arg("check").arg(&path).output().unwrap();
    assert!(!output.status.success(), "a divergence must exit non-zero");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("FAIL"), "{stderr}");
    assert!(stderr.contains("diverged"), "{stderr}");
}

#[test]
fn an_empty_directory_is_not_reported_as_success() {
    let dir = tempfile::tempdir().unwrap();
    let output = binary().arg("check").arg(dir.path()).output().unwrap();
    assert!(!output.status.success(), "nothing checked is not a pass");
}

#[test]
fn record_prints_one_line_and_changes_nothing_on_disk() {
    let path = fixtures().join("clock-and-meta.jsonl");
    let before = std::fs::read_to_string(&path).unwrap();
    let output = binary().arg("record").arg(&path).output().unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(stdout.lines().count(), 1, "{stdout}");
    assert!(stdout.trim_start().starts_with('{'), "{stdout}");
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        before,
        "record must not edit the fixture"
    );
}

#[test]
fn usage_errors_exit_with_two() {
    for args in [vec![], vec!["check"], vec!["unknown", "x"]] {
        let output = binary().args(&args).output().unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
    }
}
