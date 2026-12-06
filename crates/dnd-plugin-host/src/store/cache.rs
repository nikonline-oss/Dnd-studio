//! Derived cache hints: TTL uses time, LRU uses the order of successful calls.

use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

/// A derived cache with independent expiry and least-recently-used eviction.
///
/// Order contains exactly the map's keys, once each, from LRU to MRU. Touching a key costs
/// O(capacity); SDK capacity is bounded by the host policy. Hints are never authoritative.
#[derive(Clone, Debug)]
pub struct CacheHints {
    entries: BTreeMap<String, CacheEntry>,
    capacity: usize,
    ttl: Duration,
    order: VecDeque<String>,
}

#[derive(Clone, Debug)]
struct CacheEntry {
    value: serde_json::Value,
    expires_at: Instant,
}

impl CacheHints {
    /// Hints with `capacity` entries and a `ttl` per entry.
    #[must_use]
    pub fn new(capacity: usize, ttl: Duration) -> Self {
        Self {
            entries: BTreeMap::new(),
            capacity: capacity.max(1),
            ttl,
            order: VecDeque::new(),
        }
    }

    /// A hint, if present and not expired. A hit updates recency without extending expiry.
    pub fn get(&mut self, key: &str, now: Instant) -> Option<serde_json::Value> {
        let entry = self.entries.get(key)?;
        if now >= entry.expires_at {
            self.entries.remove(key);
            self.remove_position(key);
            return None;
        }
        let value = entry.value.clone();
        self.touch(key);
        Some(value)
    }

    /// Stores a hint, refreshing its expiry and making it most recently used.
    pub fn set(&mut self, key: &str, value: serde_json::Value, now: Instant) {
        let replacing = self.entries.contains_key(key);
        if !replacing
            && self.entries.len() >= self.capacity
            && let Some(oldest) = self.order.pop_front()
        {
            self.entries.remove(&oldest);
        }
        self.entries.insert(
            key.to_owned(),
            CacheEntry {
                value,
                expires_at: now + self.ttl,
            },
        );
        self.touch(key);
    }

    /// Drops all values and their recency positions.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
    }

    /// Entries currently held. Expired-but-unread entries still count; `get` removes them.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the cache holds nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn touch(&mut self, key: &str) {
        self.remove_position(key);
        self.order.push_back(key.to_owned());
    }

    fn remove_position(&mut self, key: &str) {
        if let Some(position) = self.order.iter().position(|candidate| candidate == key) {
            self.order.remove(position);
        }
    }
}
