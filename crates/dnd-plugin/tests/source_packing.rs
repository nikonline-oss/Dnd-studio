//! Public source packer: exact bytes, strict artifact tree and independently configurable caps.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod common;
use dnd_plugin::inspection::{InspectionLimits, pack_executable_directory};
use serde_json::{Value, json};
use std::io::{Cursor, Read};
use std::path::Path;

const SOURCE: &[u8] = b"\xef\xbb\xbfwhile (true) {} // \xc3\xa9\r\ninvalid javascript @@@";
fn tree(client: bool) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("modules")).unwrap();
    let mut manifest = common::inspection::manifest();
    if client {
        manifest["entrypoints"]["client"] = json!("modules/client.js");
        std::fs::write(dir.path().join("modules/client.js"), b"// client\r\n").unwrap();
    }
    write_manifest(dir.path(), &manifest);
    std::fs::write(dir.path().join("modules/server.js"), SOURCE).unwrap();
    dir
}
fn write_manifest(dir: &Path, value: &Value) {
    std::fs::write(
        dir.join("manifest.json"),
        serde_json::to_vec_pretty(value).unwrap(),
    )
    .unwrap();
}
fn error(dir: &Path, limits: InspectionLimits) -> String {
    pack_executable_directory(dir, limits)
        .unwrap_err()
        .code()
        .to_owned()
}

#[test]
fn deterministic_archives_preserve_manifest_source_bytes_and_their_hashes() {
    let dir = tree(false);
    let text = std::fs::read_to_string(dir.path().join("manifest.json")).unwrap();
    let manifest = format!(" \r\n{}\r\n", text.replace('\n', "\r\n")).into_bytes();
    std::fs::write(dir.path().join("manifest.json"), &manifest).unwrap();
    let (inspected, bytes) =
        pack_executable_directory(dir.path(), InspectionLimits::DEFAULT).unwrap();
    assert_eq!(inspected.sha256, dnd_plugin::hex_sha256(&bytes));
    assert_eq!(inspected.manifest.metadata.format, 3);
    assert_eq!(inspected.server.source.as_bytes(), SOURCE);
    assert_eq!(inspected.server.sha256, dnd_plugin::hex_sha256(SOURCE));
    assert!(inspected.client.is_none());
    let mut zip = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
    let mut actual = Vec::new();
    zip.by_name("manifest.json")
        .unwrap()
        .read_to_end(&mut actual)
        .unwrap();
    assert_eq!(actual, manifest);
    assert_eq!(
        zip.file_names().collect::<Result<Vec<_>, _>>().unwrap(),
        ["manifest.json", "modules/server.js"]
    );
    assert_eq!(
        pack_executable_directory(dir.path(), InspectionLimits::DEFAULT)
            .unwrap()
            .1,
        bytes
    );
    assert!(dnd_plugin::read_package(&bytes, dnd_plugin::PackageLimits::DEFAULT).is_err());
}

#[test]
fn declared_client_and_empty_sources_roundtrip_without_parsing_javascript() {
    let dir = tree(true);
    let (inspected, _) = pack_executable_directory(dir.path(), InspectionLimits::DEFAULT).unwrap();
    assert_eq!(
        inspected.client.unwrap().source.as_bytes(),
        b"// client\r\n"
    );
    for path in ["modules/server.js", "modules/client.js"] {
        std::fs::write(dir.path().join(path), b"").unwrap();
    }
    let (inspected, _) = pack_executable_directory(
        dir.path(),
        InspectionLimits {
            max_source_bytes: 0,
            ..InspectionLimits::DEFAULT
        },
    )
    .unwrap();
    assert!(inspected.server.source.is_empty());
    assert!(inspected.client.unwrap().source.is_empty());
}

#[test]
fn every_cap_accepts_the_exact_boundary_and_refuses_one_less() {
    let dir = tree(false);
    let (_, bytes) = pack_executable_directory(dir.path(), InspectionLimits::DEFAULT).unwrap();
    let manifest = std::fs::metadata(dir.path().join("manifest.json"))
        .unwrap()
        .len();
    let mut exact = InspectionLimits::DEFAULT;
    exact.max_source_bytes = SOURCE.len() as u64;
    exact.package.max_json_bytes = manifest;
    exact.package.max_total_bytes = manifest + SOURCE.len() as u64;
    exact.package.max_entries = 2;
    exact.package.max_package_bytes = bytes.len() as u64;
    assert_eq!(
        pack_executable_directory(dir.path(), exact).unwrap().1,
        bytes
    );
    for field in 0..5 {
        let mut short = exact;
        match field {
            0 => short.max_source_bytes -= 1,
            1 => short.package.max_json_bytes -= 1,
            2 => short.package.max_total_bytes -= 1,
            3 => short.package.max_entries -= 1,
            _ => short.package.max_package_bytes -= 1,
        };
        assert_eq!(error(dir.path(), short), "too_large", "field {field}");
    }
    let mut zero = exact;
    zero.package.max_entries = 0;
    assert_eq!(error(dir.path(), zero), "too_large");
    zero = exact;
    zero.package.max_package_bytes = 0;
    assert_eq!(error(dir.path(), zero), "too_large");
}

#[test]
fn missing_manifest_or_server_is_rejected_by_the_existing_inspector() {
    for path in ["manifest.json", "modules/server.js"] {
        let dir = tree(false);
        std::fs::remove_file(dir.path().join(path)).unwrap();
        assert_eq!(error(dir.path(), InspectionLimits::DEFAULT), "missing_file");
    }
}

#[test]
fn client_presence_must_match_the_manifest() {
    let dir = tree(false);
    std::fs::write(dir.path().join("modules/client.js"), b"client").unwrap();
    assert_eq!(
        error(dir.path(), InspectionLimits::DEFAULT),
        "unexpected_file"
    );
    let dir = tree(true);
    std::fs::remove_file(dir.path().join("modules/client.js")).unwrap();
    assert_eq!(error(dir.path(), InspectionLimits::DEFAULT), "missing_file");
}

#[test]
fn manifest_semantics_and_duplicate_keys_are_not_bypassed() {
    for field in ["apiVersion", "permissions", "kind", "extra"] {
        let dir = tree(false);
        let mut m = common::inspection::manifest();
        match field {
            "apiVersion" => m[field] = json!(2),
            "permissions" => m[field]["network"] = json!(["https://example.org"]),
            "kind" => m[field] = json!("system"),
            _ => m[field] = json!(true),
        };
        write_manifest(dir.path(), &m);
        assert_eq!(
            error(dir.path(), InspectionLimits::DEFAULT),
            "invalid_manifest"
        );
    }
    let dir = tree(false);
    let original = std::fs::read_to_string(dir.path().join("manifest.json")).unwrap();
    std::fs::write(
        dir.path().join("manifest.json"),
        format!("{{\"format\":3,{}", &original[1..]),
    )
    .unwrap();
    assert_eq!(
        error(dir.path(), InspectionLimits::DEFAULT),
        "invalid_manifest"
    );
}

#[test]
fn invalid_utf8_is_refused_and_never_lossily_replaced() {
    let dir = tree(false);
    std::fs::write(dir.path().join("modules/server.js"), [0xff]).unwrap();
    assert_eq!(
        error(dir.path(), InspectionLimits::DEFAULT),
        "invalid_document"
    );
}

#[test]
fn extras_hidden_files_and_nested_directories_are_not_silently_ignored() {
    for path in [
        "README.md",
        ".hidden",
        "modules/server.ts",
        "modules/client.js.map",
    ] {
        let dir = tree(false);
        std::fs::write(dir.path().join(path), b"extra").unwrap();
        assert_eq!(
            error(dir.path(), InspectionLimits::DEFAULT),
            "unexpected_file",
            "{path}"
        );
    }
    let dir = tree(false);
    std::fs::create_dir(dir.path().join("modules/nested")).unwrap();
    assert_eq!(error(dir.path(), InspectionLimits::DEFAULT), "unsafe_entry");
    let dir = tree(false);
    std::fs::remove_dir_all(dir.path().join("modules")).unwrap();
    std::fs::write(dir.path().join("modules"), b"file").unwrap();
    assert_eq!(error(dir.path(), InspectionLimits::DEFAULT), "unsafe_entry");
}

#[test]
#[cfg(unix)]
fn observable_symlinks_are_refused_including_trailing_root_components() {
    use std::os::unix::fs::symlink;
    let dir = tree(false);
    let links = tempfile::tempdir().unwrap();
    let link = links.path().join("root");
    symlink(dir.path(), &link).unwrap();
    for path in [
        link.clone(),
        link.join("."),
        std::path::PathBuf::from(format!("{}/", link.display())),
    ] {
        assert_eq!(error(&path, InspectionLimits::DEFAULT), "unsafe_entry");
    }
    for path in ["manifest.json", "modules/server.js"] {
        let dir = tree(false);
        let external = tempfile::NamedTempFile::new().unwrap();
        std::fs::remove_file(dir.path().join(path)).unwrap();
        symlink(external.path(), dir.path().join(path)).unwrap();
        assert_eq!(error(dir.path(), InspectionLimits::DEFAULT), "unsafe_entry");
    }
    let dir = tree(false);
    let external = tempfile::tempdir().unwrap();
    std::fs::remove_dir_all(dir.path().join("modules")).unwrap();
    symlink(external.path(), dir.path().join("modules")).unwrap();
    assert_eq!(error(dir.path(), InspectionLimits::DEFAULT), "unsafe_entry");
}

#[test]
#[cfg(unix)]
fn selected_ancestor_links_are_allowed_but_special_sources_are_not_opened() {
    use std::os::unix::{fs::symlink, net::UnixListener};
    let dir = tree(false);
    let links = tempfile::tempdir().unwrap();
    let alias = links.path().join("parent");
    symlink(dir.path().parent().unwrap(), &alias).unwrap();
    assert!(
        pack_executable_directory(
            &alias.join(dir.path().file_name().unwrap()),
            InspectionLimits::DEFAULT
        )
        .is_ok()
    );
    std::fs::remove_file(dir.path().join("modules/server.js")).unwrap();
    let _socket = UnixListener::bind(dir.path().join("modules/server.js")).unwrap();
    assert_eq!(error(dir.path(), InspectionLimits::DEFAULT), "unsafe_entry");
}
