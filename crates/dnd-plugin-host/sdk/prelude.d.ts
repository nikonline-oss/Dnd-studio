// Prelude SDK v0 — the authored half of the contract (ADR-0067, EV-1.2).
//
// This file is the source of truth for what a plugin author may call. Its runtime counterpart is
// `src/profile.rs` (the prelude that installs `ctx`) and `src/sdk.rs` (the operations and their
// validation). If the two disagree, the Rust side is the behaviour and this file is the bug.
//
// Module shape: guest source runs as one expression in a fresh realm and must return a string.
// A non-string return value is a guest exception; the host does not coerce values.
//
// Nothing here commits. `ctx.store` and `ctx.journal` stage changes that the host validates and
// hands to the caller as one batch; applying that batch to a campaign is a later slice (EV-1.3).
// Any refused operation discards the whole batch, even when guest code catches the error.

/** Result of one dice expression (the crate's own shape). */
export interface Roll {
  expression: unknown;
  terms: unknown[];
  total: number;
}

/** Stable identity of the running bundle, stamped by the host. */
export interface PluginIdentity {
  /** SHA-256 of the package content, lowercase hex. Also the store namespace. */
  readonly contentSha256: string;
  /** Generation of the loaded content, a positive integer. */
  readonly generation: number;
  /** Version of this SDK surface. `0` for v0. */
  readonly sdkVersion: number;
}

/** Raised by every refused SDK operation. `code` is stable and machine-readable. */
export interface SdkError extends Error {
  readonly code: string;
}

/** Snapshot of the world the caller allowed this invocation to see, deep-frozen. */
export type View = Readonly<Record<string, unknown>>;

export interface Store {
  /** A committed row of this plugin's namespace, or `undefined`. */
  get(key: string): unknown | undefined;
  /** Stages a write. Visible to later `get` calls in the same invocation; never commits here. */
  set(key: string, value: unknown): void;
  /** Stages a removal. The key reads as `undefined` for the rest of the invocation. */
  delete(key: string): void;
}

export interface Cache {
  /** A derived hint from this invocation, or `undefined`. Never authoritative. */
  get(key: string): unknown | undefined;
  /** Stores a derived hint. Losing it must never change a rule outcome. */
  set(key: string, value: unknown): void;
}

export interface Journal {
  /**
   * Stages a record for the host. `type` is a local label, not an event type: it is validated
   * as `[a-z0-9][a-z0-9._-]*` and the host stamps the namespace. It cannot become an
   * authoritative event without the commit slice's own checks.
   */
  record(type: string, payload: object): void;
}

export interface Dice {
  /**
   * Rolls an expression from entropy the host supplied for this invocation (ADR-0074).
   *
   * The same invocation always produces the same faces: a retry cannot reshuffle them. Without
   * entropy the call refuses with `rng_unavailable` rather than inventing a number. Expressions
   * with fields (`@path`) or nested rules are refused with `dice_expression_invalid`.
   */
  roll(expression: string): Roll;
}

export interface Rng {
  /**
   * Always refuses with `rng_unavailable`. A raw `u64` is not a game fact, and exposing one would
   * let a plugin build a private generator the host could not audit; use `dice.roll`.
   */
  next(): never;
}

export declare const ctx: {
  readonly plugin: PluginIdentity;
  readonly view: View;
  readonly store: Store;
  readonly cache: Cache;
  readonly journal: Journal;
  readonly dice: Dice;
  readonly rng: Rng;
};
