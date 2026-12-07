// Shared by several integration crates; each uses a different subset of these helpers.
#![allow(dead_code)]

use std::collections::BTreeMap;

use dnd_plugin_adapter::EffectLimits;
use dnd_plugin_host::store::PluginNamespace;
use dnd_plugin_host::{CacheWrite, JournalRecord, SdkEffects, StoreChange};
use serde_json::{Value, json};

pub fn namespace() -> PluginNamespace {
    PluginNamespace::new(&"a".repeat(64), 1).expect("valid namespace")
}

pub fn malformed_namespace() -> PluginNamespace {
    PluginNamespace {
        content_sha256: "not-a-sha".to_owned(),
        generation: 1,
    }
}

pub fn generation_zero_namespace() -> PluginNamespace {
    PluginNamespace {
        content_sha256: "a".repeat(64),
        generation: 0,
    }
}

pub fn limits(count: usize, bytes: usize) -> EffectLimits {
    EffectLimits::new(count, bytes).expect("positive limits")
}

pub fn high_limits() -> EffectLimits {
    limits(4096, 16 * 1024 * 1024)
}

pub fn empty_rows() -> BTreeMap<String, Value> {
    BTreeMap::new()
}

pub fn set(key: &str, value: Value) -> StoreChange {
    StoreChange {
        key: key.to_owned(),
        value: Some(value),
    }
}

pub fn delete(key: &str) -> StoreChange {
    StoreChange {
        key: key.to_owned(),
        value: None,
    }
}

pub fn journal(namespace: &PluginNamespace, kind: &str, payload: Value) -> JournalRecord {
    JournalRecord {
        namespace: namespace.content_sha256.clone(),
        kind: kind.to_owned(),
        payload,
    }
}

pub fn cache(key: &str, value: Value) -> CacheWrite {
    CacheWrite {
        key: key.to_owned(),
        value,
    }
}

pub fn deeply_nested() -> Value {
    let mut value = json!(null);
    for _ in 0..10 {
        value = Value::Array(vec![value]);
    }
    value
}

pub fn effects_bytes(effects: &SdkEffects) -> usize {
    let store = effects
        .store_changes
        .iter()
        .map(|effect| serde_json::to_vec(effect).expect("serialize").len())
        .sum::<usize>();
    let journal = effects
        .journal_records
        .iter()
        .map(|effect| serde_json::to_vec(effect).expect("serialize").len())
        .sum::<usize>();
    let cache = effects
        .cache_writes
        .iter()
        .map(|effect| serde_json::to_vec(effect).expect("serialize").len())
        .sum::<usize>();
    store + journal + cache
}
