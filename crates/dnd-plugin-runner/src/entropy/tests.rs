//! Entropy is fresh per attempt: no stored seed, no replayable stream.

use super::{EntropyUnavailable, context, fresh};

fn counting(fill: u8) -> impl FnMut(&mut [u8]) -> Result<(), EntropyUnavailable> {
    move |buf: &mut [u8]| {
        for (index, byte) in buf.iter_mut().enumerate() {
            *byte = fill.wrapping_add(index as u8);
        }
        Ok(())
    }
}

#[test]
fn a_different_draw_gives_a_different_pad_and_attempt() {
    let ctx = context("intent-1", &[7u8; 32], "abc");
    let first = fresh(&ctx, counting(1)).unwrap();
    let second = fresh(&ctx, counting(2)).unwrap();

    assert_ne!(first.pad(), second.pad(), "each attempt draws its own pad");
    assert_ne!(
        first.attempt(),
        second.attempt(),
        "the attempt number follows the pad, so a fresh draw is not mistaken for a repeat"
    );
}

#[test]
fn the_pad_is_used_exactly_as_drawn() {
    let ctx = context("intent-1", &[7u8; 32], "abc");
    let derived = fresh(&ctx, counting(9)).unwrap();
    let mut expected = [0u8; 256];
    for (index, byte) in expected.iter_mut().enumerate() {
        *byte = 9u8.wrapping_add(index as u8);
    }
    assert_eq!(derived.pad(), &expected);
}

#[test]
fn the_same_context_and_pad_produce_the_same_attempt_number() {
    // Needed only so the host fence can recognise a genuine reuse of one attempt identity; it
    // says nothing about reproducing a roll.
    let ctx = context("intent-1", &[7u8; 32], "abc");
    let once = fresh(&ctx, counting(3)).unwrap();
    let twice = fresh(&ctx, counting(3)).unwrap();
    assert_eq!(once.attempt(), twice.attempt());
}

#[test]
fn the_context_sets_each_identity_field_apart() {
    let base = context("intent-1", &[7u8; 32], "abc");
    assert_ne!(base, context("intent-2", &[7u8; 32], "abc"));
    assert_ne!(base, context("intent-1", &[8u8; 32], "abc"));
    assert_ne!(base, context("intent-1", &[7u8; 32], "abd"));
    // Length-prefixed fields: moving a byte across a boundary is not the same context.
    assert_ne!(
        context("ab", &[7u8; 32], "c"),
        context("a", &[7u8; 32], "bc")
    );
}

#[test]
fn a_failing_source_is_reported_not_papered_over() {
    let ctx = context("intent-1", &[7u8; 32], "abc");
    let result = fresh(&ctx, |_| Err(EntropyUnavailable));
    assert!(result.is_err(), "no entropy means no roll");
}
