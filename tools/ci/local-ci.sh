#!/usr/bin/env bash
# Runs the same checks as .github/workflows/ci.yml locally.
set -euo pipefail
cd "$(dirname "$0")/../.."

BINDINGS=apps/desktop/src/shared/ipc/bindings.ts
bindings_before=$(git hash-object "$BINDINGS" 2>/dev/null || echo none)

echo "== workboard";    node --test tools/workboard/tests/*.test.mjs
echo "== cargo fmt";    cargo fmt --all --check
echo "== cargo clippy"; cargo clippy --workspace --all-targets --locked -- -D warnings
echo "== cargo test";   cargo test --workspace --locked
echo "== boundaries";   bash tools/ci/check-crate-boundaries.sh

# `cargo test` regenerates the TS bindings; they must already match the Rust side.
# (insta snapshots fail their own tests on mismatch.)
echo "== generated bindings are up to date"
if [ "$(git hash-object "$BINDINGS")" != "$bindings_before" ]; then
  echo "$BINDINGS was out of date and has been regenerated — review and commit it"; exit 1
fi

echo "== release readiness"
bash tools/ci/check-release.sh

if [ -f pnpm-lock.yaml ]; then
  echo "== pnpm";       pnpm install --frozen-lockfile
  pnpm format:check
  pnpm -r --if-present lint
  pnpm -r --if-present typecheck
  node --test tools/workboard/review.test.mjs
  pnpm -r --if-present test
fi
echo "local CI: OK"
