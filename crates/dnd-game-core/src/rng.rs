//! Randomness is injected into the core (ADR-0001) so every outcome is reproducible from a seed.

/// Source of random numbers for rules (dice rolls, random tables).
pub trait GameRng {
    fn next_u64(&mut self) -> u64;
}

/// Any core-created entity id uses the same two draws, in the same order. Typed wrappers
/// belong to their caller; uniqueness retries stay with the operation's collision policy.
pub(crate) fn entity_id(rng: &mut dyn GameRng) -> dnd_protocol::Uuid {
    let bits = (u128::from(rng.next_u64()) << 64) | u128::from(rng.next_u64());
    dnd_protocol::uuid_v7_from_random(bits)
}

/// Small deterministic PRNG (SplitMix64). Used in tests and wherever reproducibility from a
/// seed matters more than cryptographic quality.
#[derive(Clone, Debug)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }
}

impl GameRng for SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_sequence() {
        let mut a = SplitMix64::new(42);
        let mut b = SplitMix64::new(42);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }
}
