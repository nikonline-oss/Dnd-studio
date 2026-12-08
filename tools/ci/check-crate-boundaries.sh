#!/usr/bin/env bash
# Enforces internal dependency boundaries from CLAUDE.md §4 / ADR-0001.
# For each crate: the set of direct normal dependencies starting with `dnd-` must be a subset of the allow-list.
set -euo pipefail

declare -A ALLOWED=(
  [dnd-protocol]=""
  [dnd-expr]=""
  [dnd-dice]="dnd-expr"
  [dnd-game-core]="dnd-protocol dnd-dice dnd-expr"
  [dnd-db]="dnd-protocol dnd-game-core"
  [dnd-plugin]="dnd-protocol dnd-expr"
  # Executable plugin host: the process boundary and its helper. It may depend on `dnd-dice` only
  # (ADR-0074): the host re-verifies every reported dice draw with the same roll semantics the core
  # uses, instead of growing a second parser. `dnd-dice` in turn pulls `dnd-expr`. Everything else
  # stays forbidden, so the guest side still cannot reach core, DB, protocol or asset crates.
  [dnd-plugin-host]="dnd-dice"
  # SDK reports -> private protocol facts only (ADR-0076). The adapter reuses game-core's one
  # roll-to-wire conversion; it performs no I/O, admits nothing, and keeps the process/VM host
  # out of core, protocol and DB.
  [dnd-plugin-adapter]="dnd-game-core dnd-plugin-host dnd-protocol"
  # The only place where a guest process and the campaign database meet (EV-1.3).
  [dnd-plugin-runner]="dnd-db dnd-game-core dnd-plugin dnd-plugin-adapter dnd-plugin-host dnd-protocol"
  [dnd-assets]="dnd-protocol"
  # dnd-net also fetches and verifies the signed plugin index (CLAUDE.md §4).
  [dnd-net]="dnd-protocol dnd-plugin"
)

# Crates that must stay free of I/O, async runtimes and Tauri.
PURE_CRATES="dnd-protocol dnd-game-core dnd-dice dnd-expr"
FORBIDDEN_IN_PURE="tokio sqlx tauri axum reqwest object_store"

status=0
for crate in "${!ALLOWED[@]}"; do
  deps=$(cargo tree -p "$crate" -e normal --depth 1 --prefix none --format '{p}' 2>/dev/null \
    | tail -n +2 | awk '{print $1}' | sort -u)
  for dep in $deps; do
    if [[ $dep == dnd-* ]] && [[ " ${ALLOWED[$crate]} " != *" $dep "* ]]; then
      echo "boundary violation: $crate -> $dep (allowed: ${ALLOWED[$crate]:-none})"
      status=1
    fi
  done
  if [[ " $PURE_CRATES " == *" $crate "* ]]; then
    all=$(cargo tree -p "$crate" -e normal --prefix none --format '{p}' 2>/dev/null | awk '{print $1}' | sort -u)
    for bad in $FORBIDDEN_IN_PURE; do
      if grep -qx "$bad" <<<"$all"; then
        echo "boundary violation: pure crate $crate transitively depends on $bad"
        status=1
      fi
    done
  fi
done

if [[ $status -eq 0 ]]; then echo "crate boundaries OK"; fi
exit $status
