//! Definition validation and evaluation retain different empty/range policies.

use super::*;

#[test]
fn action_validation_distinguishes_empty_predicates_from_required_bounded_ranges() {
    let state = world();
    let original = &state.plugins["srd5"];
    assert_eq!(check_plugin(original), Ok(()));
    for (condition, range, valid) in [
        ("", "0", true),
        (" ", "0", false),
        ("", "", false),
        ("", "1000", true),
        ("", "1001", false),
    ] {
        let mut plugin = original.clone();
        let action = plugin
            .system
            .as_mut()
            .unwrap()
            .mechanics
            .actions
            .iter_mut()
            .find(|a| a.id == "melee_attack")
            .unwrap();
        action.condition = condition.into();
        action.range_cells = range.into();
        let expected = if valid {
            Ok(())
        } else {
            Err(RejectReason::invalid("plugin_action"))
        };
        assert_eq!(
            check_plugin(&plugin),
            expected,
            "condition={condition:?}, range={range:?}"
        );
    }
}
