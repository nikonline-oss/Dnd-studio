//! Public cache guarantees: derived data, independent TTL and LRU call order.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use dnd_plugin_host::store::CacheHints;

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
    // Distinct instants still work: TTL follows time and recency follows the call order.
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

#[test]
fn equal_timestamp_hits_move_the_key_to_most_recent() {
    let now = Instant::now();
    let mut cache = CacheHints::new(2, Duration::from_secs(30));
    cache.set("a", serde_json::json!(1), now);
    cache.set("b", serde_json::json!(2), now);
    assert_eq!(cache.get("a", now), Some(serde_json::json!(1)));
    cache.set("c", serde_json::json!(3), now);
    assert_eq!(cache.get("b", now), None);
    assert_eq!(cache.get("a", now), Some(serde_json::json!(1)));
    assert_eq!(cache.get("c", now), Some(serde_json::json!(3)));
    assert_eq!(cache.len(), 2);
}

#[test]
fn overwrites_refresh_recency_and_do_not_create_duplicate_positions() {
    let now = Instant::now();
    let mut cache = CacheHints::new(2, Duration::from_secs(30));
    cache.set("a", serde_json::json!(1), now);
    cache.set("b", serde_json::json!(2), now);
    cache.set("a", serde_json::json!(10), now);
    cache.set("c", serde_json::json!(3), now);
    assert_eq!(cache.get("b", now), None);
    assert_eq!(cache.get("a", now), Some(serde_json::json!(10)));
    cache.set("a", serde_json::json!(11), now);
    cache.set("d", serde_json::json!(4), now);
    assert_eq!(cache.get("c", now), None);
    assert_eq!(cache.get("a", now), Some(serde_json::json!(11)));
    assert_eq!(cache.len(), 2);
}

#[test]
fn misses_and_clear_do_not_leave_ghost_order_entries() {
    let now = Instant::now();
    let mut cache = CacheHints::new(2, Duration::from_secs(30));
    cache.set("b", serde_json::json!(2), now);
    cache.set("a", serde_json::json!(1), now);
    assert_eq!(cache.get("missing", now), None);
    cache.set("c", serde_json::json!(3), now);
    assert_eq!(cache.get("b", now), None);
    assert_eq!(cache.get("a", now), Some(serde_json::json!(1)));
    cache.clear();
    assert!(cache.is_empty());
    cache.set("b", serde_json::json!(2), now);
    cache.set("a", serde_json::json!(1), now);
    cache.set("c", serde_json::json!(3), now);
    assert_eq!(cache.len(), 2);
    assert_eq!(cache.get("b", now), None);
    assert_eq!(cache.get("a", now), Some(serde_json::json!(1)));
}

#[test]
fn a_hit_does_not_extend_ttl_and_the_expiry_boundary_is_exact() {
    let now = Instant::now();
    let mut cache = CacheHints::new(2, Duration::from_secs(10));
    cache.set("a", serde_json::json!(1), now);
    assert_eq!(
        cache.get("a", now + Duration::from_secs(9)),
        Some(serde_json::json!(1))
    );
    assert_eq!(cache.get("a", now + Duration::from_secs(10)), None);
    assert!(cache.is_empty());
}

#[test]
fn expired_keys_can_be_reinserted_without_stale_recency() {
    let now = Instant::now();
    let mut cache = CacheHints::new(2, Duration::from_secs(10));
    cache.set("a", serde_json::json!(1), now);
    cache.set("b", serde_json::json!(2), now + Duration::from_secs(1));
    let later = now + Duration::from_secs(10);
    assert_eq!(cache.get("a", later), None);
    cache.set("a", serde_json::json!(10), later);
    cache.set("c", serde_json::json!(3), later);
    assert_eq!(cache.get("b", later), None);
    assert_eq!(cache.get("a", later), Some(serde_json::json!(10)));
    assert_eq!(cache.len(), 2);
}

#[test]
fn zero_capacity_still_holds_one_entry_and_zero_ttl_expires_at_once() {
    let now = Instant::now();
    let mut one = CacheHints::new(0, Duration::from_secs(10));
    one.set("z", serde_json::json!(1), now);
    one.set("a", serde_json::json!(2), now);
    assert_eq!(one.len(), 1);
    assert_eq!(one.get("z", now), None);
    assert_eq!(one.get("a", now), Some(serde_json::json!(2)));
    let mut zero = CacheHints::new(2, Duration::ZERO);
    for key in ["a", "b", "a"] {
        zero.set(key, serde_json::json!(1), now);
        assert_eq!(zero.get(key, now), None);
        assert!(zero.is_empty());
    }
}

#[test]
fn recency_tracks_calls_even_when_timestamps_move_backwards() {
    let now = Instant::now();
    let mut cache = CacheHints::new(2, Duration::from_secs(30));
    cache.set("a", serde_json::json!(1), now + Duration::from_millis(5));
    cache.set("b", serde_json::json!(2), now + Duration::from_millis(6));
    assert_eq!(
        cache.get("a", now + Duration::from_millis(1)),
        Some(serde_json::json!(1))
    );
    cache.set("c", serde_json::json!(3), now + Duration::from_millis(7));
    assert_eq!(cache.get("b", now + Duration::from_millis(8)), None);
}
