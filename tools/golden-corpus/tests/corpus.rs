//! The runner must detect known corruption and refuse what it does not understand.
//!
//! A fixture is only as good as its ability to fail: these tests break real fixtures and require
//! that the break is reported, not tolerated.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use dnd_golden_corpus::{CorpusError, Fixture, parse, run};

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("{}/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn parsed(name: &str) -> Fixture {
    parse(&fixture(name)).unwrap()
}

#[test]
fn the_stored_corpus_passes() {
    for name in [
        "character-sheet.jsonl",
        "clock-and-meta.jsonl",
        "void-and-scene.jsonl",
    ] {
        let fixture = parsed(name);
        let replayed = run(&fixture).unwrap();
        assert_eq!(replayed.events, fixture.expected.events, "{name}");
    }
}

#[test]
fn replay_is_repeatable() {
    let fixture = parsed("character-sheet.jsonl");
    let first = run(&fixture).unwrap();
    let second = run(&fixture).unwrap();
    assert_eq!(first, second, "the same fixture gives the same result");
}

#[test]
fn a_changed_event_is_detected() {
    let text = fixture("character-sheet.jsonl");
    // Hit points 4 → 5 is one character inside the escaped sheet string; the hash must notice.
    let tampered = text.replace(r#"\"hp\":4"#, r#"\"hp\":5"#);
    assert_ne!(
        tampered, text,
        "the fixture must contain the byte to change"
    );
    let error = run(&parse(&tampered).unwrap()).unwrap_err();
    assert!(
        matches!(error, CorpusError::Diverged { .. }),
        "expected a divergence, got {error}"
    );
}

#[test]
fn reordering_events_is_detected() {
    let text = fixture("character-sheet.jsonl");
    let mut lines: Vec<&str> = text.lines().collect();
    // Swap the two event lines, keeping the header and the expectation in place.
    let (first, second) = (lines[1], lines[2]);
    lines[1] = second;
    lines[2] = first;
    let reordered = lines.join("\n");

    // Either the parser refuses the order or the hash disagrees; both are honest failures.
    match parse(&reordered) {
        Ok(fixture) => {
            let error = run(&fixture).unwrap_err();
            assert!(
                matches!(error, CorpusError::Diverged { .. }),
                "expected a divergence after reordering, got {error}"
            );
        }
        Err(CorpusError::Malformed { .. }) => {}
        Err(other) => panic!("unexpected refusal: {other}"),
    }
}

#[test]
fn a_wrong_stored_hash_is_detected() {
    let text = fixture("clock-and-meta.jsonl");
    let tampered = text.replace(
        "5a213e653c219700ddfe6a125ae0b2f46e1cb407eb0c7ec81d5c397ee5b322db",
        &"0".repeat(64),
    );
    let error = run(&parse(&tampered).unwrap()).unwrap_err();
    assert!(matches!(error, CorpusError::Diverged { .. }));
}

#[test]
fn a_truncated_file_is_refused() {
    let text = fixture("clock-and-meta.jsonl");
    let mut lines: Vec<&str> = text.lines().collect();
    lines.pop(); // drop the expectation
    let error = parse(&lines.join("\n")).unwrap_err();
    assert!(
        matches!(error, CorpusError::Incomplete("expectation")),
        "got {error}"
    );
}

#[test]
fn a_miscounted_expectation_is_refused() {
    let text = fixture("clock-and-meta.jsonl").replace("\"events\":2", "\"events\":3");
    let error = parse(&text).unwrap_err();
    assert!(
        matches!(error, CorpusError::CountMismatch { .. }),
        "got {error}"
    );
}

#[test]
fn an_unknown_hash_version_is_refused_instead_of_rederived() {
    let text = fixture("clock-and-meta.jsonl").replace("\"hash_version\":1", "\"hash_version\":2");
    let error = parse(&text).unwrap_err();
    match error {
        CorpusError::UnsupportedVersion { kind, found, .. } => {
            assert_eq!((kind, found), ("hash", 2));
        }
        other => panic!("expected an unsupported hash version, got {other}"),
    }
}

#[test]
fn an_unknown_format_version_is_refused() {
    let text = fixture("clock-and-meta.jsonl").replace("\"format\":1", "\"format\":9");
    let error = parse(&text).unwrap_err();
    assert!(
        matches!(error, CorpusError::UnsupportedVersion { kind, .. } if kind == "fixture format"),
        "got {error}"
    );
}

#[test]
fn unknown_header_fields_are_refused_not_ignored() {
    let text = fixture("clock-and-meta.jsonl")
        .replace("\"description\"", "\"future_field\":true,\"description\"");
    let error = parse(&text).unwrap_err();
    assert!(
        matches!(error, CorpusError::Malformed { line: 1, .. }),
        "got {error}"
    );
}

#[test]
fn content_after_the_expectation_is_refused() {
    let text = format!(
        "{}\n{{\"kind\":\"fog_reset\",\"map_id\":\"01900000-0000-7000-8000-0000000000d1\",\"covered\":true}}\n",
        fixture("clock-and-meta.jsonl")
    );
    let error = parse(&text).unwrap_err();
    assert!(
        matches!(error, CorpusError::Malformed { .. }),
        "got {error}"
    );
}

#[test]
fn recording_reproduces_the_stored_expectation_of_a_passing_fixture() {
    // `record` exists for deliberate re-recording; on a passing fixture it must agree with the
    // stored line, otherwise the two paths disagree about the canonical state.
    for name in [
        "character-sheet.jsonl",
        "clock-and-meta.jsonl",
        "void-and-scene.jsonl",
    ] {
        let text = fixture(name);
        let (fixture, line) = dnd_golden_corpus::record(&text).unwrap();
        let stored = serde_json::to_string(&fixture.expected).unwrap();
        assert_eq!(line, stored, "{name}");
        assert_eq!(
            fixture.expected.final_state_hash,
            parse(&text).unwrap().expected.final_state_hash,
            "{name}"
        );
    }
}

#[test]
fn an_empty_campaign_hash_is_distinct_from_every_stored_fixture() {
    // Guards the corpus itself: a fixture whose hash equals the empty state records nothing.
    use dnd_game_core::{GameState, state_hash};
    let empty = state_hash(&GameState::new("corpus")).to_hex();
    for name in ["character-sheet.jsonl", "clock-and-meta.jsonl"] {
        assert_ne!(
            parsed(name).expected.final_state_hash,
            empty,
            "{name} must record a state change"
        );
    }
}

#[test]
fn journal_only_facts_leave_the_state_unchanged() {
    // The void/scene fixture records that these events are journal facts: same hash as an empty
    // campaign, by design. If that changes, the fixture must be re-recorded deliberately.
    use dnd_game_core::{GameState, state_hash};
    let empty = state_hash(&GameState::new("corpus")).to_hex();
    assert_eq!(
        parsed("void-and-scene.jsonl").expected.final_state_hash,
        empty
    );
}
