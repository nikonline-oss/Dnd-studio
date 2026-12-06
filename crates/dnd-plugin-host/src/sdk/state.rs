//! Rust-owned SDK state and the closed Prelude bridge dispatcher.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::encoding::{EncodeError, encode_json};
use crate::store::{self, CacheHints, Overlay, PluginNamespace, StoreError};

use super::dice::{self, Pad};
use super::limits::{Counter, mutates};
use super::validation::check_hint;
use super::{CacheWrite, DiceDraw, JournalRecord, SdkEffects, StoreChange, journal_problem};

/// SDK state for one helper invocation.
///
/// The state lives in Rust and is reachable from the guest only through the prelude's closed
/// bridge function, which the prelude removes from the global object before guest source runs.
#[derive(Debug)]
pub struct SdkState {
    namespace: PluginNamespace,
    overlay: Overlay,
    cache: CacheHints,
    journal: Vec<JournalRecord>,
    cache_writes: Vec<CacheWrite>,
    dice_draws: Vec<DiceDraw>,
    poisoned: Option<&'static str>,
    now: Instant,
    budget: Counter,
    /// Entropy for `ctx.dice.roll`; `None` keeps every draw refused (ADR-0074).
    pad: Option<Vec<u8>>,
    /// How far the pad has been walked by earlier draws of this invocation.
    dice_cursor: usize,
}

impl SdkState {
    /// State over the guest's own namespace and committed rows.
    ///
    /// `now` is read once: cache expiry is derived data, and a single instant per invocation
    /// keeps repeated runs of the same bundle comparable.
    #[must_use]
    pub fn new(
        namespace: PluginNamespace,
        committed: BTreeMap<String, Value>,
        cache_entries: usize,
        cache_ttl: Duration,
        effect_count: usize,
        effect_bytes: usize,
    ) -> Self {
        Self {
            overlay: Overlay::new(namespace.clone(), committed),
            cache: CacheHints::new(cache_entries, cache_ttl),
            journal: Vec::new(),
            cache_writes: Vec::new(),
            dice_draws: Vec::new(),
            poisoned: (effect_count == 0 || effect_bytes == 0).then_some("effects_limit"),
            now: Instant::now(),
            budget: Counter::new(effect_count, effect_bytes),
            pad: None,
            dice_cursor: 0,
            namespace,
        }
    }

    /// Supplies the dice pad for this invocation.
    ///
    /// The bytes come from the caller, derived from a host secret and the invocation identity; the
    /// crate never generates entropy itself (ADR-0050/ADR-0074).
    #[must_use]
    pub fn with_dice_pad(mut self, pad: Vec<u8>) -> Self {
        self.pad = Some(pad);
        self
    }

    /// The namespace this state reads and stages for.
    #[must_use]
    pub fn namespace(&self) -> &PluginNamespace {
        &self.namespace
    }

    /// The first refused operation's code, if the batch is dead.
    #[must_use]
    pub fn poisoned(&self) -> Option<&'static str> {
        self.poisoned
    }

    /// The staged batch, or an empty batch once the invocation is poisoned.
    #[must_use]
    pub fn effects(&self) -> SdkEffects {
        if self.poisoned.is_some() {
            return SdkEffects::default();
        }
        SdkEffects {
            store_changes: self
                .overlay
                .changes()
                .into_iter()
                .map(|(key, value)| StoreChange { key, value })
                .collect(),
            journal_records: self.journal.clone(),
            cache_writes: self.cache_writes.clone(),
            dice_draws: self.dice_draws.clone(),
        }
    }

    /// Moves a successful invocation's bounded batch without cloning its values.
    #[must_use]
    pub fn into_effects(self) -> SdkEffects {
        if self.poisoned.is_some() {
            return SdkEffects::default();
        }
        SdkEffects {
            store_changes: self
                .overlay
                .into_changes()
                .into_iter()
                .map(|(key, value)| StoreChange { key, value })
                .collect(),
            journal_records: self.journal,
            cache_writes: self.cache_writes,
            dice_draws: self.dice_draws,
        }
    }

    /// Checks remaining call/byte budgets before the bridge converts or parses a payload.
    pub(crate) fn preflight(
        &mut self,
        operation: &str,
        raw_bytes: usize,
    ) -> Result<(), &'static str> {
        if let Some(code) = self.poisoned {
            return Err(code);
        }
        if mutates(operation)
            && let Err(code) = self.budget.preflight(raw_bytes)
        {
            self.poisoned = Some(code);
            return Err(code);
        }
        Ok(())
    }

    /// Handles one bridge call from the prelude and returns a JSON envelope.
    ///
    /// The envelope is the whole protocol: `{"ok":true,…}` or `{"ok":false,"code":…}`. Values
    /// cross the boundary as compact JSON text, so the guest cannot hand the host a live object.
    pub fn dispatch(&mut self, operation: &str, first: &str, second: &str) -> String {
        if let Some(code) = self.poisoned {
            return failure(code);
        }
        match self
            .preflight(operation, second.len())
            .and_then(|()| self.apply(operation, first, second))
            .and_then(Answer::into_json)
        {
            Ok(answer) => answer,
            Err(code) => {
                self.poisoned = Some(code);
                failure(code)
            }
        }
    }

    fn apply(
        &mut self,
        operation: &str,
        first: &str,
        second: &str,
    ) -> Result<Answer, &'static str> {
        match operation {
            // Only Prelude-local validation codes may enter through this private bridge path.
            // dispatch records the refusal before JS receives an error, including caught errors.
            "sdk.reject" => Err(match first {
                "key_invalid" => "key_invalid",
                "not_json" => "not_json",
                "journal_type_invalid" => "journal_type_invalid",
                "effects_limit" => "effects_limit",
                "value_too_large" => "value_too_large",
                "dice_expression_invalid" => "dice_expression_invalid",
                _ => "unknown_operation",
            }),
            "store.get" => {
                store::validate_key(first).map_err(StoreError::code)?;
                Ok(match self.overlay.get(first) {
                    Some(value) => Answer::Found(value.clone()),
                    None => Answer::Absent,
                })
            }
            "store.set" => {
                let value = parse(second)?;
                store::validate_key(first).map_err(StoreError::code)?;
                store::check_value(&value).map_err(StoreError::code)?;
                let effect = StoreChange {
                    key: first.to_owned(),
                    value: Some(value),
                };
                self.budget.reserve(&effect)?;
                if let Some(value) = effect.value {
                    self.overlay.set(first, value).map_err(StoreError::code)?;
                }
                Ok(Answer::Done)
            }
            "store.delete" => {
                store::validate_key(first).map_err(StoreError::code)?;
                self.budget.reserve(&StoreChange {
                    key: first.to_owned(),
                    value: None,
                })?;
                self.overlay.delete(first).map_err(StoreError::code)?;
                Ok(Answer::Done)
            }
            "cache.get" => {
                store::validate_key(first).map_err(StoreError::code)?;
                Ok(match self.cache.get(first, self.now) {
                    Some(value) => Answer::Found(value),
                    None => Answer::Absent,
                })
            }
            "cache.set" => {
                store::validate_key(first).map_err(StoreError::code)?;
                let value = parse(second)?;
                check_hint(&value).map_err(StoreError::code)?;
                let effect = CacheWrite {
                    key: first.to_owned(),
                    value,
                };
                self.budget.reserve(&effect)?;
                self.cache.set(first, effect.value.clone(), self.now);
                self.cache_writes.push(effect);
                Ok(Answer::Done)
            }
            "journal.record" => {
                let payload = parse(second)?;
                if let Some(problem) = journal_problem(first, &payload) {
                    return Err(problem.code());
                }
                let effect = JournalRecord {
                    namespace: self.namespace.content_sha256.clone(),
                    kind: first.to_owned(),
                    payload,
                };
                self.budget.reserve(&effect)?;
                self.journal.push(effect);
                Ok(Answer::Done)
            }
            "dice.roll" => {
                let effect = self.draw_dice(first)?;
                self.budget.reserve(&effect)?;
                let value = serde_json::to_value(&effect.roll).map_err(|_| "not_json")?;
                self.dice_draws.push(effect);
                Ok(Answer::Found(value))
            }
            // A raw `u64` is not a game fact: exposing one would let a guest build a private
            // generator the host cannot audit (ADR-0074).
            "rng.next" => Err("rng_unavailable"),
            _ => Err("unknown_operation"),
        }
    }
}

impl SdkState {
    /// Rolls one expression from the pad and advances the cursor.
    ///
    /// The pad is taken out and put back so a refused draw leaves it exactly where it was: a
    /// failure must not shift the stream for a later, successful call.
    fn draw_dice(&mut self, expression: &str) -> Result<DiceDraw, &'static str> {
        let Some(bytes) = self.pad.take() else {
            // No entropy supplied: refuse rather than invent a number.
            return Err("rng_unavailable");
        };
        let mut pad = Pad::at(&bytes, self.dice_cursor);
        let offset = pad.cursor();
        let result = dice::roll(expression, &mut pad);
        let consumed = pad.cursor() - offset;
        self.dice_cursor = pad.cursor();
        self.pad = Some(bytes);
        let roll = result?;
        Ok(DiceDraw {
            expression: expression.to_owned(),
            offset,
            bytes: consumed,
            roll,
        })
    }
}

/// What one bridge call produced.
enum Answer {
    Found(Value),
    Absent,
    Done,
}

impl Answer {
    fn into_json(self) -> Result<String, &'static str> {
        let envelope = match self {
            Self::Found(value) => json!({ "ok": true, "found": true, "value": value }),
            Self::Absent => json!({ "ok": true, "found": false }),
            Self::Done => json!({ "ok": true }),
        };
        let bytes =
            encode_json(&envelope, store::MAX_VALUE_BYTES + 256).map_err(|error| match error {
                EncodeError::TooLarge => "value_too_large",
                EncodeError::Json(_) => "not_json",
            })?;
        String::from_utf8(bytes).map_err(|_| "not_json")
    }
}

fn failure(code: &str) -> String {
    json!({ "ok": false, "code": code }).to_string()
}

fn parse(text: &str) -> Result<Value, &'static str> {
    serde_json::from_str(text).map_err(|_| "not_json")
}
