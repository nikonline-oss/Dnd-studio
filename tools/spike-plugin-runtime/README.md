# Dev-only runtime spike

Fixed-corpus QuickJS research; no campaign, RPC, plugin package or game-core
integration. See the [approved plan](../../docs/plugin-runtime-spike-plan.md),
[contract](../../docs/plugin-runtime-contract.md) and
[measurements](../../docs/plugin-runtime-spike-report.md).

```sh
cargo run --locked -p dnd-spike-plugin-runtime -- process all
cargo run --locked -p dnd-spike-plugin-runtime -- thread all
cargo test --locked -p dnd-spike-plugin-runtime
```

The CLI accepts only a mode and a known corpus case, not user JS/files/bytecode.
Each stdout line is a versioned JSON report. Both modes use a disposable child
under the parent supervisor; `thread` adds a dedicated thread inside that child.
This comparison measures thread overhead within the same process boundary, not
an unsupervised production thread against a production service.

Cases: healthy, exception, loop, recursion, memory, output, forbidden, fresh-state,
worker-exit, deadline, pipe-flood, bad-report, report-version, report-case,
report-mode and report-config. Known faults produce structured outcomes with exit0;
usage, I/O or supervisor infrastructure errors exit nonzero. `--worker` is the
internal helper protocol for fixed cases, not a way to load executable packages.

Modules: corpus fixes inputs; executor owns fresh Runtime/Context and limits;
worker selects direct/thread execution; supervisor bounds pipes/deadline/reaping;
report owns wire identity/config/metrics; main owns CLI. `tests/cli.rs` checks
public results/recovery rather than private helpers.

The profile adds only Eval/JSON intrinsics to base objects, replaces Date/random,
and does not register filesystem/network/loader/timers/native modules. These
checks do not prove a full security sandbox. Runtime memory and stack limits are
VM controls, the interrupt is a wall deadline, and the parent timeout includes
spawn/IPC/reaping. The post-evaluation VM memory sample is not a peak or RSS;
unsupported CPU/RSS metrics are null. A worker exit fixture does not simulate
all native faults. No production go/no-go follows from a green test run alone.
