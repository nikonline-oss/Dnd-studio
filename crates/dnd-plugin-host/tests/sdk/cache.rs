//! Cache LRU under the SDK's single fixed invocation instant.
use super::*;

#[test]
fn sdk_cache_evicts_by_call_order_and_reports_writes_in_call_order() {
    let mut policy = policy();
    policy.cache_entries = Some(2);
    let host = Host::new(policy, helper()).unwrap();
    let source = "ctx.cache.set('a',1);ctx.cache.set('b',2);ctx.cache.get('a');ctx.cache.set('c',3);JSON.stringify([ctx.cache.get('a'),ctx.cache.get('b'),ctx.cache.get('c')])";
    let first = run(&host, source);
    let second = run(&host, source);
    for outcome in [&first, &second] {
        assert_eq!(outcome.outcome, GuestOutcome::Ok);
        assert_eq!(value(outcome), "[1,null,3]");
        assert!(outcome.effects.store_changes.is_empty());
        assert!(outcome.effects.journal_records.is_empty());
        assert_eq!(
            outcome
                .effects
                .cache_writes
                .iter()
                .map(|w| w.key.as_str())
                .collect::<Vec<_>>(),
            ["a", "b", "c"]
        );
        assert_eq!(
            outcome
                .effects
                .cache_writes
                .iter()
                .map(|w| w.value.clone())
                .collect::<Vec<_>>(),
            [json!(1), json!(2), json!(3)]
        );
    }
    assert_eq!(first.value, second.value);
    assert_eq!(first.effects, second.effects);
}
