//! The fixed JS profile the helper evaluates guest source under.
//!
//! This is a narrow profile, not a general sandbox: the context is created with an explicit
//! intrinsic list, no ambient host globals are registered, nondeterministic entries are replaced
//! with refusals, and every host capability the guest can reach is the allowlist in [`PRELUDE`]
//! (ADR-0067). The prelude builds `ctx` from a closed bridge function and removes that function
//! from the global object before guest source runs, so guest code can call the SDK operations but
//! cannot obtain the bridge itself.

/// Profile id echoed in requests and diagnostics.
pub const PROFILE_ID: &str = "plugin-sdk-v0";

/// Intrinsics the helper context is created with: eval plus JSON only.
///
/// Everything else the default context would expose (such as `performance`) stays absent, which
/// the runtime spike verified on this engine version.
pub const PROFILE_NAME: &str = "eval+json+prelude";

/// Bootstrap evaluated in a fresh realm before the guest source and before the prelude.
///
/// Wall-clock time and ambient randomness are refused instead of silently returning data that
/// the rules engine could not replay.
pub const BOOTSTRAP: &str = r#"
    globalThis.Date = class {
        constructor() { throw new Error('DeterminismViolationError'); }
        static now() { throw new Error('DeterminismViolationError'); }
    };
    Math.random = () => { throw new Error('DeterminismViolationError'); };
"#;

/// The runtime half of the Prelude SDK v0 contract; `sdk/prelude.d.ts` is the authored half.
///
/// The helper defines two globals before evaluating this text: `__sdk`, the bridge function, and
/// `__sdk_bootstrap`, a JSON string with the plugin identity and the `view` snapshot. The prelude
/// captures the bridge in its closure, deletes both globals and installs `ctx` as a non-writable,
/// non-configurable property. Guest code therefore cannot read state outside the snapshot, open a
/// second channel, replace an operation or recover the bridge after this text has run.
///
/// Values cross the bridge as JSON: the guest hands over JSON text, so it cannot pass a live
/// object or a getter into the host, and the host answers with a value inside the envelope.
pub const PRELUDE: &str = r#"
(function () {
    'use strict';
    const bridge = __sdk;
    const parse = JSON.parse;
    const stringify = JSON.stringify;
    const isFinite = Number.isFinite;
    const SdkError = Error;
    const boot = parse(__sdk_bootstrap);
    delete globalThis.__sdk;
    delete globalThis.__sdk_bootstrap;

    function fail(code) {
        const error = new SdkError('sdk_error: ' + code);
        error.code = code;
        return error;
    }

    function call(operation, first, second) {
        const answer = parse(bridge(
            operation,
            first === undefined ? '' : first,
            second === undefined ? '' : second,
        ));
        if (!answer.ok) throw fail(answer.code);
        return answer;
    }

    function reject(code) {
        // call throws the Rust-recorded first refusal, even if an earlier error was caught.
        call('sdk.reject', code, '');
    }

    function key(value) {
        if (typeof value !== 'string') reject('key_invalid');
        return value;
    }

    function toJson(value) {
        const kind = typeof value;
        if (kind === 'function' || kind === 'symbol' || kind === 'bigint') reject('not_json');
        if (kind === 'number' && !isFinite(value)) reject('not_json');
        let text;
        try {
            text = stringify(value);
        } catch (error) {
            reject('not_json');
        }
        if (text === undefined) reject('not_json');
        return text;
    }

    function read(operation, name) {
        const answer = call(operation, key(name), '');
        return answer.found ? answer.value : undefined;
    }

    function freeze(value) {
        if (value === null || typeof value !== 'object') return value;
        const names = Object.keys(value);
        for (let index = 0; index < names.length; index += 1) freeze(value[names[index]]);
        return Object.freeze(value);
    }

    const store = {
        get(name) { return read('store.get', name); },
        set(name, value) { call('store.set', key(name), toJson(value)); },
        delete(name) { call('store.delete', key(name)); },
    };

    const cache = {
        get(name) { return read('cache.get', name); },
        set(name, value) { call('cache.set', key(name), toJson(value)); },
    };

    const journal = {
        record(type, payload) {
            if (typeof type !== 'string') reject('journal_type_invalid');
            call('journal.record', type, toJson(payload));
        },
    };

    // Deterministic randomness with an audit record is EV-1.4. The refusal goes through the same
    // bridge as every other operation, so it is recorded and the batch is discarded like any other
    // refused call instead of looking like a plain guest exception.
    // The expression goes in the first argument slot; the guest cannot pass a live object.
    const dice = {
        roll(expression) {
            // A non-string goes through the bridge so the refusal is recorded and the batch is
            // discarded, exactly like every other refused operation.
            if (typeof expression !== 'string') {
                call('sdk.reject', 'dice_expression_invalid', '');
            }
            const answer = call('dice.roll', expression, '');
            return answer.found ? answer.value : undefined;
        },
    };
    const rng = { next() { call('rng.next', '', ''); } };

    const ctx = Object.freeze({
        plugin: Object.freeze(boot.plugin),
        view: freeze(boot.view),
        store: Object.freeze(store),
        cache: Object.freeze(cache),
        journal: Object.freeze(journal),
        dice: Object.freeze(dice),
        rng: Object.freeze(rng),
    });

    Object.defineProperty(globalThis, 'ctx', {
        value: ctx,
        writable: false,
        enumerable: true,
        configurable: false,
    });
})();
"#;
