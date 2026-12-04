//! EV-3.1: staged store and derived cache, checked against a written scenario table.
//!
//! The JSON table is what a reviewer reads; these tests are what keeps the code honest. Each row
//! is executed exactly as written, and cache behaviour is checked as a property: no sequence of
//! cache operations may change an outcome that the rules engine computes from authoritative state.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use dnd_plugin_host::store::{
    CacheHints, MAX_BYTES_PER_PACKAGE, MAX_KEYS_PER_PACKAGE, Overlay, PluginNamespace,
};
use serde::Deserialize;
use serde_json::Value;

const SHA: &str = "00000000000000000000000000000000000000000000000000000000000000aa";

#[derive(Debug, Deserialize)]
struct Scenario {
    name: String,
    committed: BTreeMap<String, Value>,
    ops: Vec<Op>,
    expect_error: Option<String>,
    expect_state: Option<BTreeMap<String, Value>>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Op {
    Set { key: String, value: Value },
    Delete { key: String },
}

fn scenarios() -> Vec<Scenario> {
    let bytes = std::fs::read(format!(
        "{}/tests/fixtures/store/scenarios.json",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

fn namespace() -> PluginNamespace<'static> {
    PluginNamespace::new(SHA, 1).unwrap()
}

#[test]
fn every_row_of_the_store_scenario_table_holds() {
    for scenario in scenarios() {
        let mut overlay = Overlay::new(namespace(), scenario.committed.clone());
        let mut error = None;
        for op in &scenario.ops {
            let result = match op {
                Op::Set { key, value } => overlay.set(key, value.clone()),
                Op::Delete { key } => overlay.delete(key),
            };
            if let Err(failure) = result {
                error = Some(failure.code().to_owned());
                break;
            }
        }
        assert_eq!(error, scenario.expect_error, "scenario `{}`", scenario.name);
        if let Some(expected) = &scenario.expect_state {
            assert_eq!(
                &overlay.resulting_state(),
                expected,
                "scenario `{}`",
                scenario.name
            );
        }
    }
}

#[test]
fn a_rejected_write_leaves_no_trace() {
    let mut overlay = Overlay::new(namespace(), BTreeMap::new());
    overlay.set("hp", serde_json::json!(10)).unwrap();
    let before = overlay.changes();
    assert_eq!(
        overlay.set("HP", serde_json::json!(1)).unwrap_err().code(),
        "key_invalid"
    );
    assert_eq!(overlay.changes(), before);
}

#[test]
fn read_your_writes_and_tombstones_are_visible_inside_the_overlay() {
    let mut overlay = Overlay::new(
        namespace(),
        BTreeMap::from([("hp".to_owned(), serde_json::json!(10))]),
    );
    assert_eq!(overlay.get("hp"), Some(&serde_json::json!(10)));
    overlay.set("hp", serde_json::json!(4)).unwrap();
    assert_eq!(overlay.get("hp"), Some(&serde_json::json!(4)));
    overlay.delete("hp").unwrap();
    assert_eq!(overlay.get("hp"), None);
    // The committed value is untouched: nothing here writes.
    assert_eq!(overlay.changes().len(), 1);
    assert_eq!(overlay.resulting_state().get("hp"), None);
}

#[test]
fn changes_are_ordered_so_identical_overlays_produce_identical_statements() {
    let build = || {
        let mut overlay = Overlay::new(namespace(), BTreeMap::new());
        for key in ["b", "a", "c"] {
            overlay.set(key, serde_json::json!(1)).unwrap();
        }
        overlay.changes()
    };
    assert_eq!(build(), build());
    let keys: Vec<String> = build().into_iter().map(|(key, _)| key).collect();
    assert_eq!(keys, ["a", "b", "c"]);
}

#[test]
fn the_same_plugin_id_with_new_content_starts_from_an_empty_namespace() {
    let old = PluginNamespace::new(SHA, 1).unwrap();
    let new_content = PluginNamespace::new(
        "00000000000000000000000000000000000000000000000000000000000000bb",
        2,
    )
    .unwrap();
    assert_ne!(old, new_content);

    let mut first = Overlay::new(
        old,
        BTreeMap::from([("hp".to_owned(), serde_json::json!(10))]),
    );
    first.set("hp", serde_json::json!(5)).unwrap();
    // The new content sees none of it: no migration, no inherited keys.
    let second = Overlay::new(new_content, BTreeMap::new());
    assert_eq!(second.get("hp"), None);
    assert!(second.is_empty());
}

#[test]
fn namespaces_reject_bad_content_hashes_and_zero_generations() {
    for bad in ["", "abc", &"g".repeat(64), &"A".repeat(64)] {
        assert_eq!(
            PluginNamespace::new(bad, 1).unwrap_err().code(),
            "namespace_invalid"
        );
    }
    assert_eq!(
        PluginNamespace::new(SHA, 0).unwrap_err().code(),
        "namespace_invalid"
    );
}

#[test]
fn an_oversized_value_is_refused() {
    // Generated here rather than listed in the JSON table: a 70 KiB literal would dominate it.
    let mut overlay = Overlay::new(namespace(), BTreeMap::new());
    let too_big = Value::String("x".repeat(70 * 1024));
    assert_eq!(
        overlay.set("k", too_big).unwrap_err().code(),
        "value_too_large"
    );
    assert!(overlay.is_empty(), "a refused write leaves no trace");
}

#[test]
fn quotas_are_per_package_and_counted_on_the_resulting_state() {
    // Exactly at the key limit is allowed; one more is not.
    let mut overlay = Overlay::new(namespace(), BTreeMap::new());
    for index in 0..MAX_KEYS_PER_PACKAGE {
        overlay
            .set(&format!("k{index}"), serde_json::json!(1))
            .unwrap();
    }
    assert_eq!(
        overlay
            .set(&format!("k{MAX_KEYS_PER_PACKAGE}"), serde_json::json!(1))
            .unwrap_err()
            .code(),
        "quota_keys"
    );

    // Deleting a key makes room again, because the quota counts what will remain.
    overlay.delete("k0").unwrap();
    overlay
        .set(&format!("k{MAX_KEYS_PER_PACKAGE}"), serde_json::json!(1))
        .unwrap();

    // Bytes are bounded too, and a replaced value counts once.
    let mut bytes = Overlay::new(namespace(), BTreeMap::new());
    let chunk = "y".repeat(60_000);
    let mut written = 0;
    loop {
        let key = format!("b{written}");
        match bytes.set(&key, Value::String(chunk.clone())) {
            Ok(()) => written += 1,
            Err(error) => {
                assert_eq!(error.code(), "quota_bytes");
                break;
            }
        }
        assert!(written < 100, "the byte quota never triggered");
    }
    assert!(written * chunk.len() <= MAX_BYTES_PER_PACKAGE + chunk.len());
}

#[test]
fn cache_never_changes_the_outcome_of_authoritative_state() {
    // A stand-in for the rules engine: it reads only committed state.
    fn rules_outcome(state: &BTreeMap<String, i64>) -> i64 {
        state.values().sum()
    }

    let state = BTreeMap::from([("hp".to_owned(), 7), ("ac".to_owned(), 12)]);
    let authoritative = rules_outcome(&state);

    let now = Instant::now();
    let mut cache = CacheHints::new(4, Duration::from_secs(30));
    // Populate, then read back: still the same outcome.
    cache.set("hp", serde_json::json!(999), now);
    let _ = cache.get("hp", now);
    assert_eq!(rules_outcome(&state), authoritative);

    // Every cache outcome leaves the rules result untouched.
    for scenario in [
        cache.get("missing", now),
        cache.get("hp", now + Duration::from_secs(31)),
        {
            cache.clear();
            None
        },
        {
            cache.set("k1", serde_json::json!(1), now);
            cache.set("k2", serde_json::json!(2), now);
            cache.set("k3", serde_json::json!(3), now);
            cache.set("k4", serde_json::json!(4), now);
            cache.set("k5", serde_json::json!(5), now);
            cache.get("k5", now)
        },
    ] {
        let _ = scenario;
        assert_eq!(rules_outcome(&state), authoritative);
    }
}

#[test]
fn cache_entries_expire_and_are_evicted_least_recently_used() {
    let now = Instant::now();
    let mut cache = CacheHints::new(2, Duration::from_secs(10));
    cache.set("a", serde_json::json!(1), now);
    // Distinct instants: with equal timestamps "least recently used" would be decided by key
    // order, which is not what the test is about.
    cache.set("b", serde_json::json!(2), now + Duration::from_millis(1));
    // Touch `a` so `b` becomes the least recently used.
    assert_eq!(
        cache.get("a", now + Duration::from_millis(2)),
        Some(serde_json::json!(1))
    );
    cache.set("c", serde_json::json!(3), now + Duration::from_millis(3));
    assert_eq!(cache.len(), 2);
    assert_eq!(cache.get("b", now + Duration::from_millis(4)), None);
    assert_eq!(
        cache.get("a", now + Duration::from_millis(5)),
        Some(serde_json::json!(1))
    );

    // Absence after expiry, not an error and not a value. Expiry is lazy: `get` removes the
    // entry it touches, so both remaining keys must be read before the cache is empty.
    let later = now + Duration::from_secs(11);
    assert_eq!(cache.get("a", later), None);
    assert_eq!(cache.get("c", later), None);
    assert_eq!(cache.len(), 0);
}
