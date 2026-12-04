//! Observable manifest/source behavior of the separate format-3 inspector.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::inspection as fixture;
use common::{Package, content_package};
use dnd_plugin::inspection::*;
use dnd_plugin::{PLUGIN_FORMAT, hex_sha256, read_package};
use serde_json::{Value, json};

fn inspect(package: Package) -> dnd_plugin::PluginResult<ExecutableInspection> {
    inspect_executable_package(&package.build(), InspectionLimits::DEFAULT)
}

#[test]
fn source_inspection_keeps_the_real_identity_and_has_no_client_by_default() {
    let bytes = fixture::package().build();
    let result = inspect_executable_package(&bytes, InspectionLimits::DEFAULT).unwrap();
    assert_eq!(result.sha256, hex_sha256(&bytes));
    assert_eq!(result.manifest.metadata.format, EXECUTABLE_SOURCE_FORMAT);
    assert_eq!(result.manifest.metadata.id, "source-plugin");
    assert_eq!(
        result.manifest.metadata.version,
        dnd_plugin::semver::Version::new(1, 0, 0)
    );
    assert_eq!(result.manifest.api_version, INSPECTION_API_VERSION);
    assert!(result.manifest.permissions.network.is_empty());
    assert!(result.manifest.permissions.storage.is_empty());
    assert!(result.manifest.permissions.rpc.is_empty());
    assert_eq!(result.server.path, SERVER_MODULE);
    assert_eq!(result.server.source.as_bytes(), fixture::SOURCE);
    assert_eq!(result.server.sha256, hex_sha256(fixture::SOURCE));
    assert!(result.client.is_none());
}

#[test]
fn client_is_explicit_and_zip_order_does_not_determine_admission() {
    let mut value = fixture::manifest();
    value["entrypoints"]["client"] = json!(CLIENT_MODULE);
    let first = fixture::with_client().build();
    let last = Package::new()
        .file(CLIENT_MODULE, b"this is opaque client text".as_slice())
        .file(SERVER_MODULE, fixture::SOURCE)
        .json("manifest.json", &value)
        .build();
    let a = inspect_executable_package(&first, InspectionLimits::DEFAULT).unwrap();
    let b = inspect_executable_package(&last, InspectionLimits::DEFAULT).unwrap();
    assert_ne!(a.sha256, b.sha256);
    assert_eq!(a.manifest, b.manifest);
    assert_eq!(a.server, b.server);
    assert_eq!(a.client, b.client);
    assert_eq!(a.client.unwrap().path, CLIENT_MODULE);
}

#[test]
fn source_is_exact_utf8_data_even_when_it_is_not_valid_or_safe_javascript() {
    for source in [
        "\u{feff}// привет\r\nexport default 1;\r\n",
        "not javascript {{{\0",
        "while (true) {}",
        "import 'https://invalid.example/module.js';\nthrow new Error('do not run');",
        "",
    ] {
        let result = inspect(fixture::package().file(SERVER_MODULE, source.as_bytes())).unwrap();
        assert_eq!(result.server.source.as_bytes(), source.as_bytes());
        assert_eq!(result.server.sha256, hex_sha256(source.as_bytes()));
    }
}

#[test]
fn both_sources_require_utf8_without_lossy_replacement() {
    for name in [SERVER_MODULE, CLIENT_MODULE] {
        let err = inspect(fixture::with_client().file(name, vec![0xff, 0xfe])).unwrap_err();
        assert_eq!(err.code(), "invalid_document");
        assert!(err.to_string().contains(name));
    }
}

#[test]
fn missing_manifest_or_declared_modules_and_orphan_client_are_rejected() {
    for (package, code, name) in [
        (
            fixture::package().without("manifest.json"),
            "missing_file",
            "manifest.json",
        ),
        (
            fixture::package().without(SERVER_MODULE),
            "missing_file",
            SERVER_MODULE,
        ),
        (
            fixture::with_client().without(CLIENT_MODULE),
            "missing_file",
            CLIENT_MODULE,
        ),
        (
            fixture::package().file(CLIENT_MODULE, b"client".as_slice()),
            "unexpected_file",
            CLIENT_MODULE,
        ),
    ] {
        let err = inspect(package).unwrap_err();
        assert_eq!(err.code(), code);
        assert!(err.to_string().contains(name));
    }
}

#[test]
fn required_manifest_fields_cannot_default_into_authority_or_entrypoints() {
    for field in [
        "id",
        "format",
        "version",
        "name",
        "kind",
        "authors",
        "license",
        "app_compat",
        "apiVersion",
        "permissions",
        "entrypoints",
    ] {
        let mut value = fixture::manifest();
        value.as_object_mut().unwrap().remove(field);
        assert_eq!(
            inspect(fixture::package().json("manifest.json", &value))
                .unwrap_err()
                .code(),
            "invalid_manifest",
            "{field}"
        );
    }
    for field in ["network", "storage", "rpc"] {
        let mut value = fixture::manifest();
        value["permissions"].as_object_mut().unwrap().remove(field);
        assert_eq!(
            inspect(fixture::package().json("manifest.json", &value))
                .unwrap_err()
                .code(),
            "invalid_manifest",
            "{field}"
        );
    }
}

#[test]
fn unknown_fields_and_nonempty_requests_are_rejected_recursively() {
    for (pointer, replacement) in [
        ("/signed", json!(true)),
        ("/apiVersion", json!(2)),
        ("/apiVersion", json!(-1)),
        ("/apiVersion", json!("1")),
        ("/apiVersion", json!(1.0)),
        ("/apiVersion", Value::Null),
        ("/kind", json!("system")),
        ("/kind", json!("theme")),
        ("/kind", json!("ui")),
        ("/permissions/network", json!(["https://example.com"])),
        ("/permissions/storage", json!(["campaign"])),
        ("/permissions/rpc", json!(["x"])),
        ("/permissions/network", json!(false)),
        ("/permissions/filesystem", json!([])),
        ("/entrypoints/export", json!("run")),
        ("/entrypoints/server", Value::Null),
        ("/entrypoints/client", Value::Null),
        ("/name/fr", json!("Nom")),
        ("/objects", json!({"Item":{"schemaVersion":1}})),
    ] {
        let mut value = fixture::manifest();
        let (parent, key) = pointer.rsplit_once('/').unwrap();
        value
            .pointer_mut(parent)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .insert(key.to_owned(), replacement);
        assert_eq!(
            inspect(fixture::package().json("manifest.json", &value))
                .unwrap_err()
                .code(),
            "invalid_manifest",
            "{pointer}"
        );
    }
}

#[test]
fn entrypoint_paths_are_exact_not_urls_traversals_or_case_variants() {
    for field in ["server", "client"] {
        for path in [
            "../server.js",
            "/modules/server.js",
            "modules/Server.js",
            "modules/server.ts",
            "modules\\server.js",
            "https://example.com/server.js",
            "modules/nested/server.js",
            "",
        ] {
            let mut value = fixture::manifest();
            value["entrypoints"][field] = json!(path);
            assert_eq!(
                inspect(fixture::package().json("manifest.json", &value))
                    .unwrap_err()
                    .code(),
                "invalid_manifest",
                "{field} {path}"
            );
        }
    }
}

#[test]
fn common_identity_and_dependency_rules_are_not_bypassed() {
    for (field, bad) in [
        ("id", json!("Bad_Id")),
        ("version", json!("not-semver")),
        ("app_compat", json!("bad range")),
        ("authors", json!([])),
        ("dependencies", json!({"source-plugin":"^1"})),
        ("dependencies", json!({"other":"bad range"})),
        ("name", json!({"fr":"Nom"})),
        ("license", json!("")),
    ] {
        let mut value = fixture::manifest();
        value[field] = bad;
        let err = inspect(fixture::package().json("manifest.json", &value)).unwrap_err();
        assert_eq!(err.code(), "invalid_manifest", "{field}");
        if field == "dependencies" && value[field].get("source-plugin").is_some() {
            assert!(err.to_string().contains("a plugin cannot depend on itself"));
        }
    }
    let mut value = fixture::manifest();
    value["dependencies"] = json!({"some-system":"^2"});
    let result = inspect(fixture::package().json("manifest.json", &value)).unwrap();
    assert_eq!(
        result.manifest.metadata.dependencies["some-system"].to_string(),
        "^2"
    );
}

#[test]
fn duplicate_keys_are_rejected_before_value_schema_and_typed_parsing() {
    let base = serde_json::to_string(&fixture::manifest()).unwrap();
    for (from, to) in [
        (r#""apiVersion":1"#, r#""apiVersion":1,"\u0061piVersion":1"#),
        (r#""format":3"#, r#""format":3,"format":2"#),
        (
            r#""server":"modules/server.js""#,
            r#""server":"modules/server.js","server":"modules/server.js""#,
        ),
        (r#""network":[]"#, r#""network":[],"network":[]"#),
        (r#""ru":"Тест""#, r#""ru":"Тест","\u0072u":"Тест""#),
        (
            r#""dependencies":{}"#,
            r#""dependencies":{"other":"^1","other":"^1"}"#,
        ),
    ] {
        assert!(base.contains(from), "fixture {from}");
        let err =
            inspect(fixture::package().file("manifest.json", base.replace(from, to).into_bytes()))
                .unwrap_err();
        assert_eq!(err.code(), "invalid_manifest");
        assert!(err.to_string().contains("duplicate JSON key"), "{err}");
    }
}

#[test]
fn json_must_be_single_bounded_depth_document_with_valid_scalars() {
    let base = serde_json::to_string(&fixture::manifest()).unwrap();
    for raw in [
        format!("{base} {{}}"),
        "null".to_owned(),
        "[]".to_owned(),
        "{broken".to_owned(),
        base.replace("\"apiVersion\":1", "\"apiVersion\":1e9999"),
    ] {
        assert_eq!(
            inspect(fixture::package().file("manifest.json", raw.into_bytes()))
                .unwrap_err()
                .code(),
            "invalid_manifest"
        );
    }
    let err = inspect(fixture::package().file("manifest.json", vec![0xff])).unwrap_err();
    assert_eq!(err.code(), "invalid_manifest");
    let deep = format!("{{\"nested\":{}0{}}}", "[".repeat(150), "]".repeat(150));
    let err = inspect(fixture::package().file("manifest.json", deep.into_bytes())).unwrap_err();
    assert_eq!(err.code(), "invalid_manifest");
    assert!(
        err.to_string().contains("recursion limit exceeded"),
        "{err}"
    );
}

#[test]
fn duplicate_key_diagnostics_do_not_repeat_unbounded_attacker_strings() {
    let key = "x".repeat(4096);
    let raw = format!("{{{key:?}:0,{key:?}:1}}");
    let err = inspect(fixture::package().file("manifest.json", raw.into_bytes())).unwrap_err();
    assert_eq!(err.code(), "invalid_manifest");
    assert!(err.to_string().len() < 300);
}

#[test]
fn legacy_and_source_admission_are_separate_and_legacy_duplicates_are_unchanged() {
    assert_eq!(PLUGIN_FORMAT, 2);
    assert_eq!(fixture::package().code(), "unexpected_file");
    assert_eq!(
        Package::new()
            .json("manifest.json", &fixture::manifest())
            .code(),
        "unsupported_format"
    );
    for format in [0, 1, 2, 4, u64::MAX] {
        let mut value = fixture::manifest();
        value["format"] = json!(format);
        assert_eq!(
            inspect(fixture::package().json("manifest.json", &value))
                .unwrap_err()
                .code(),
            "unsupported_format"
        );
    }
    for format in [1, 2] {
        let mut value = common::manifest("legacy", "content");
        value["format"] = json!(format);
        for field in ["apiVersion", "permissions", "entrypoints"] {
            let mut extra = value.clone();
            extra[field] = fixture::manifest()[field].clone();
            assert_eq!(
                Package::new().json("manifest.json", &extra).code(),
                "invalid_manifest"
            );
        }
        assert_eq!(
            inspect(Package::new().json("manifest.json", &value))
                .unwrap_err()
                .code(),
            "unsupported_format"
        );
        assert!(
            Package::new()
                .json("manifest.json", &value)
                .file(SERVER_MODULE, fixture::SOURCE)
                .read()
                .is_err()
        );
    }
    let raw = serde_json::to_string(&common::manifest("legacy", "content"))
        .unwrap()
        .replace("\"format\":1", "\"format\":2,\"format\":1");
    let legacy = Package::new()
        .file("manifest.json", raw.into_bytes())
        .read()
        .unwrap();
    assert_eq!(legacy.manifest.format, 1);
    assert!(
        read_package(
            &content_package().build(),
            dnd_plugin::PackageLimits::DEFAULT
        )
        .is_ok()
    );
}
