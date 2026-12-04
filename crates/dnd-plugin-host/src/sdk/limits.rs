//! Cumulative SDK calls, independent of final-overlay deduplication and the report frame.

use serde::Serialize;

use crate::encoding::json_len;

#[derive(Debug)]
pub(super) struct Counter {
    calls: usize,
    bytes: usize,
}

impl Counter {
    pub(super) fn new(calls: usize, bytes: usize) -> Self {
        Self { calls, bytes }
    }

    pub(super) fn preflight(&self, raw_bytes: usize) -> Result<(), &'static str> {
        if self.calls == 0 || raw_bytes > self.bytes {
            return Err("effects_limit");
        }
        Ok(())
    }

    pub(super) fn reserve(&mut self, effect: &impl Serialize) -> Result<(), &'static str> {
        self.preflight(0)?;
        let size = json_len(effect, self.bytes).map_err(|_| "effects_limit")?;
        self.calls -= 1;
        self.bytes -= size;
        Ok(())
    }
}

pub(super) fn mutates(operation: &str) -> bool {
    matches!(
        operation,
        "store.set" | "store.delete" | "cache.set" | "journal.record"
    )
}
