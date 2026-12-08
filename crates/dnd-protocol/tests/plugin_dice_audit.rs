//! EV-1.4b: audited dice draws are bounded, contiguous facts, not a claim about the roll.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use dnd_protocol::{
    DiceRollDto, DiceTermDto, Event,
    plugin_store::{
        MAX_PLUGIN_BATCH_BYTES, MAX_PLUGIN_DICE_EXPRESSION_BYTES, MAX_PLUGIN_DICE_ROLL_BYTES,
        PluginBatchBudget, PluginDiceDraw, PluginJournalRecord, PluginStoreChange,
        PluginStoreError, validate_dice_draws, validate_event_batch,
    },
};
use serde_json::Value;

fn namespace(tag: char) -> String {
    tag.to_string().repeat(64)
}

fn roll() -> DiceRollDto {
    // A legitimate constant wire shape, not proof that a helper rolled anything.
    DiceRollDto {
        expression: "5".to_owned(),
        terms: vec![DiceTermDto {
            negative: false,
            notation: "5".to_owned(),
            subtotal: 5,
            dice: Vec::new(),
        }],
        total: 5,
    }
}

fn draw(expression: &str, offset: u32, bytes: u32) -> PluginDiceDraw {
    // The claimed expression is structural only; the fixed roll below is not a math proof.
    PluginDiceDraw {
        expression: expression.to_owned(),
        offset,
        bytes,
        roll: roll(),
    }
}

fn draw_with_encoded_len(len: usize, expression: &str) -> PluginDiceDraw {
    // Size-only filler: this raw DTO is not a provenance-bearing roll.
    let mut draw = PluginDiceDraw {
        expression: expression.to_owned(),
        offset: 0,
        bytes: 0,
        roll: DiceRollDto {
            expression: String::new(),
            terms: Vec::new(),
            total: 4,
        },
    };
    let base = serde_json::to_vec(&draw).unwrap().len();
    assert!(base <= len, "base {base} exceeds target {len}");
    draw.roll.expression = "x".repeat(len - base);
    assert_eq!(serde_json::to_vec(&draw).unwrap().len(), len);
    draw
}

fn dice_event(namespace: &str, draws: Vec<PluginDiceDraw>) -> Event {
    Event::PluginDiceRolled {
        plugin_sha256: namespace.to_owned(),
        draws,
    }
}

fn store_event_of_size(size: usize, namespace: &str) -> Event {
    Event::PluginStoreChanged {
        plugin_sha256: namespace.to_owned(),
        changes: vec![PluginStoreChange::Set {
            key: "a".to_owned(),
            value: Value::String("v".repeat(size - 3)),
        }],
    }
}

fn journal_event_of_size(size: usize, namespace: &str) -> Event {
    Event::PluginJournalRecorded {
        plugin_sha256: namespace.to_owned(),
        records: vec![PluginJournalRecord {
            kind: "j".to_owned(),
            payload: Value::String("p".repeat(size - 3)),
        }],
    }
}

#[test]
fn the_global_draw_count_is_256_over_all_facts_and_namespaces() {
    let exact = vec![
        dice_event(
            &namespace('a'),
            (0..128).map(|_| draw("1d6", 0, 0)).collect(),
        ),
        dice_event(
            &namespace('b'),
            (0..128).map(|_| draw("1d6", 0, 0)).collect(),
        ),
    ];
    assert_eq!(validate_event_batch(&exact), Ok(()));

    let over = vec![
        dice_event(
            &namespace('a'),
            (0..128).map(|_| draw("1d6", 0, 0)).collect(),
        ),
        dice_event(
            &namespace('b'),
            (0..128).map(|_| draw("1d6", 0, 0)).collect(),
        ),
        dice_event(&namespace('c'), vec![draw("1d6", 0, 0)]),
    ];
    assert_eq!(
        validate_event_batch(&over),
        Err(PluginStoreError::DiceCount)
    );
}

#[test]
fn each_fact_starts_its_own_cursor_at_zero() {
    let events = vec![
        dice_event(&namespace('a'), vec![draw("1d6", 0, 8)]),
        dice_event(&namespace('b'), vec![draw("1d6", 0, 8)]),
    ];
    assert_eq!(validate_event_batch(&events), Ok(()));

    let bundled = vec![dice_event(
        &namespace('a'),
        vec![draw("1d6", 0, 8), draw("1d6", 0, 8)],
    )];
    assert_eq!(
        validate_event_batch(&bundled),
        Err(PluginStoreError::DiceInvalid)
    );
}

#[test]
fn one_fact_has_a_contiguous_aligned_cursor_inside_the_pad() {
    let cases = [
        vec![draw("1d6", 0, 8), draw("1d6", 16, 8)],
        vec![draw("1d6", 0, 4)],
        vec![draw("1d6", 0, 264)],
        vec![draw("1d6", 0, 256), draw("1d6", 256, 8)],
        vec![draw("1d6", 0, u32::MAX - 7)],
    ];
    for draws in cases {
        assert_eq!(
            validate_dice_draws(&draws),
            Err(PluginStoreError::DiceInvalid)
        );
    }

    // Zero bytes is a constant roll and keeps the cursor where it is.
    assert!(validate_dice_draws(&[draw("5", 0, 0), draw("5", 0, 0)]).is_ok());
}

#[test]
fn expressions_must_be_nonblank_and_fit_256_utf8_bytes() {
    for expression in ["", "   ", "\t\n"] {
        assert_eq!(
            validate_dice_draws(&[draw(expression, 0, 0)]),
            Err(PluginStoreError::DiceInvalid)
        );
    }

    let at_cap = "é".repeat(MAX_PLUGIN_DICE_EXPRESSION_BYTES / 2);
    assert_eq!(at_cap.len(), MAX_PLUGIN_DICE_EXPRESSION_BYTES);
    assert!(validate_dice_draws(&[draw(&at_cap, 0, 0)]).is_ok());

    let over = format!("a{}", "é".repeat(MAX_PLUGIN_DICE_EXPRESSION_BYTES / 2));
    assert_eq!(over.len(), MAX_PLUGIN_DICE_EXPRESSION_BYTES + 1);
    assert_eq!(
        validate_dice_draws(&[draw(&over, 0, 0)]),
        Err(PluginStoreError::DiceInvalid)
    );
}

#[test]
fn one_fact_carries_at_most_256_draws() {
    let draws: Vec<PluginDiceDraw> = (0..=256).map(|_| draw("1d6", 0, 0)).collect();
    assert_eq!(
        validate_dice_draws(&draws),
        Err(PluginStoreError::DiceCount)
    );
}

#[test]
fn the_full_serialized_draw_has_an_8_kib_bound() {
    let exact = draw_with_encoded_len(MAX_PLUGIN_DICE_ROLL_BYTES, "1d6");
    assert_eq!(
        validate_dice_draws(&[exact]),
        Ok(MAX_PLUGIN_DICE_ROLL_BYTES)
    );

    let over = draw_with_encoded_len(MAX_PLUGIN_DICE_ROLL_BYTES + 1, "1d6");
    assert_eq!(
        validate_dice_draws(&[over]),
        Err(PluginStoreError::ValueInvalid)
    );

    // A roll whose own JSON fits 8 KiB is still refused once the draw's expression and byte
    // range are included in the same bound.
    let mut roll_only_fits = PluginDiceDraw {
        expression: "1d6".to_owned(),
        offset: 0,
        bytes: 0,
        roll: DiceRollDto {
            expression: String::new(),
            terms: Vec::new(),
            total: 4,
        },
    };
    let base = serde_json::to_vec(&roll_only_fits.roll).unwrap().len();
    roll_only_fits.roll.expression = "x".repeat(MAX_PLUGIN_DICE_ROLL_BYTES - 1 - base);
    assert_eq!(
        serde_json::to_vec(&roll_only_fits.roll).unwrap().len(),
        MAX_PLUGIN_DICE_ROLL_BYTES - 1
    );
    assert!(serde_json::to_vec(&roll_only_fits).unwrap().len() > MAX_PLUGIN_DICE_ROLL_BYTES);
    assert_eq!(
        validate_dice_draws(&[roll_only_fits]),
        Err(PluginStoreError::ValueInvalid)
    );
}

#[test]
fn an_unsafe_total_is_refused_by_the_canonical_encoder() {
    let mut draw = draw("1d6", 0, 0);
    draw.roll.total = 9_007_199_254_740_993;
    assert_eq!(
        validate_dice_draws(&[draw]),
        Err(PluginStoreError::NotJsSafe)
    );
}

#[test]
fn the_event_batch_budget_counts_store_journal_and_full_draws_together() {
    assert_eq!(
        254 * MAX_PLUGIN_DICE_ROLL_BYTES + 2 * MAX_PLUGIN_DICE_ROLL_BYTES,
        MAX_PLUGIN_BATCH_BYTES
    );
    let namespace = namespace('a');
    let exact_draws = (0..254)
        .map(|_| draw_with_encoded_len(MAX_PLUGIN_DICE_ROLL_BYTES, "1d6"))
        .collect();
    let exact = vec![
        store_event_of_size(MAX_PLUGIN_DICE_ROLL_BYTES, &namespace),
        dice_event(&namespace, exact_draws),
        journal_event_of_size(MAX_PLUGIN_DICE_ROLL_BYTES, &namespace),
    ];
    assert_eq!(validate_event_batch(&exact), Ok(()));

    let over_draws = (0..254)
        .map(|_| draw_with_encoded_len(MAX_PLUGIN_DICE_ROLL_BYTES, "1d6"))
        .collect();
    // One byte over the full batch, still inside the journal payload cap.
    let over = vec![
        store_event_of_size(MAX_PLUGIN_DICE_ROLL_BYTES, &namespace),
        dice_event(&namespace, over_draws),
        journal_event_of_size(MAX_PLUGIN_DICE_ROLL_BYTES + 1, &namespace),
    ];
    assert_eq!(
        validate_event_batch(&over),
        Err(PluginStoreError::BatchBytes)
    );
}

#[test]
fn a_refused_include_does_not_charge_the_shared_budget() {
    let namespace = namespace('a');
    let mut budget = PluginBatchBudget::default();
    budget
        .include(&store_event_of_size(MAX_PLUGIN_DICE_ROLL_BYTES, &namespace))
        .unwrap();

    let over = dice_event(
        &namespace,
        (0..256)
            .map(|_| draw_with_encoded_len(MAX_PLUGIN_DICE_ROLL_BYTES, "1d6"))
            .collect(),
    );
    assert_eq!(budget.include(&over), Err(PluginStoreError::BatchBytes));

    let exact = dice_event(
        &namespace,
        (0..255)
            .map(|_| draw_with_encoded_len(MAX_PLUGIN_DICE_ROLL_BYTES, "1d6"))
            .collect(),
    );
    assert_eq!(budget.include(&exact), Ok(()));
}

#[test]
fn dice_facts_use_the_same_private_namespace_rule() {
    let event = dice_event("not-a-namespace", vec![draw("1d6", 0, 0)]);
    assert_eq!(
        validate_event_batch(&[event]),
        Err(PluginStoreError::Namespace)
    );
}
