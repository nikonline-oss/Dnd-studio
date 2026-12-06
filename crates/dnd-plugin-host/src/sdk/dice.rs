//! `ctx.dice.roll` over caller-supplied entropy (ADR-0074).
//!
//! The helper never reads a random source. It walks a pad the caller derived from a host secret and
//! the invocation identity, so the same invocation always produces the same faces, and a retry of
//! the same intent cannot reshuffle them. The host re-runs the same functions on the same pad, so a
//! reported draw is checked against the crate's own semantics rather than against `total`.
//!
//! `ctx.rng.next` stays refused: a raw `u64` is not a game fact, and exposing one would let a guest
//! build a private generator the host could not audit.

use dnd_dice::{DiceError, DiceRng, Expr, NoFields, Roll};

/// Entropy bytes and how far a draw has walked through them.
#[derive(Debug)]
pub struct Pad<'a> {
    bytes: &'a [u8],
    cursor: usize,
    exhausted: bool,
}

impl<'a> Pad<'a> {
    /// A pad over `bytes`; an empty pad refuses every draw.
    #[must_use]
    pub fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            cursor: 0,
            exhausted: false,
        }
    }

    /// A pad positioned at `cursor`, for the second and later draws of one invocation.
    #[must_use]
    pub fn at(bytes: &'a [u8], cursor: usize) -> Self {
        Self {
            bytes,
            cursor,
            exhausted: false,
        }
    }

    /// Where the next draw starts.
    #[must_use]
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Whether a draw asked for more bytes than the pad holds.
    #[must_use]
    pub fn is_exhausted(&self) -> bool {
        self.exhausted
    }
}

impl DiceRng for Pad<'_> {
    fn next_u64(&mut self) -> u64 {
        let end = self.cursor.saturating_add(8);
        let Some(chunk) = self.bytes.get(self.cursor..end) else {
            // Nothing is invented: the flag turns this into `rng_unavailable` after the roll.
            self.exhausted = true;
            return 0;
        };
        self.cursor = end;
        u64::from_le_bytes(chunk.try_into().unwrap_or([0; 8]))
    }
}

/// Rolls `expression` from the pad.
///
/// Fields (`@path`) and nested rules are refused: v0 has no field lookup, and silently returning
/// zero for an unknown field would produce a plausible number with no basis.
pub fn roll(expression: &str, pad: &mut Pad<'_>) -> Result<Roll, &'static str> {
    let expr = Expr::parse(expression).map_err(|_| "dice_expression_invalid")?;
    let roll = expr.roll(&NoFields, pad).map_err(|error| match error {
        // A source that keeps returning rejected values is an exhausted pad, not a bad
        // expression: the guest must see "no entropy left", not "your syntax is wrong".
        DiceError::RngExhausted => "rng_unavailable",
        _ => "dice_expression_invalid",
    })?;
    if pad.is_exhausted() {
        return Err("rng_unavailable");
    }
    Ok(roll)
}

/// Re-evaluates a reported roll from the pad and compares the complete result.
///
/// Comparing the whole [`Roll`] is what makes a same-total substitution visible: `3+4` and `2+5`
/// share a total but not their dice.
pub fn verify_roll(
    expression: &str,
    pad: &mut Pad<'_>,
    reported: &Roll,
) -> Result<(), &'static str> {
    let actual = roll(expression, pad)?;
    if &actual != reported {
        return Err("dice_mismatch");
    }
    Ok(())
}
