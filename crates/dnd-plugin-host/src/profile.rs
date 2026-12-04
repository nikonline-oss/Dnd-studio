//! The fixed JS profile the helper evaluates guest source under.
//!
//! This is a narrow research profile, not a general sandbox: the context is created with an
//! explicit intrinsic list, no host globals are registered, and nondeterministic entries are
//! replaced with refusals. A stronger profile belongs to the SDK slice, where each host
//! capability is granted deliberately.

/// Profile id echoed in requests and diagnostics.
pub const PROFILE_ID: &str = "content-deny-all-v0";

/// Intrinsics the helper context is created with: eval plus JSON only.
///
/// Everything else the default context would expose (such as `performance`) stays absent, which
/// the runtime spike verified on this engine version.
pub const PROFILE_NAME: &str = "eval+json";

/// Bootstrap evaluated in a fresh realm before the guest source.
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
