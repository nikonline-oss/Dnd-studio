# Runtime spike: результат ограниченного исследования

Дата: 2026-12-01. Linux x86_64, Rust1.99.1, rquickjs0.15.0, **debug build**.
План n-44c894b0ae0b подтверждён агентом по поручению владельца;
[tool](../tools/spike-plugin-runtime/README.md), [план](plugin-runtime-spike-plan.md),
[контракт](plugin-runtime-contract.md), [решения](plugin-evolution-decisions.md).

## Результаты corpus

Один CLI parent последовательно исполняет16 cases; healthy стоит последним,
после ошибок/лимитов/тайм-аута/повреждённых отчётов. Для обоих режимов он возвращает42.
Восстановление этого же parent проверяется public integration test.

| Case           | Process         | Thread внутри supervised child |
| -------------- | --------------- | ------------------------------ |
| exception      | guest_exception | guest_exception                |
| loop           | interrupt       | interrupt                      |
| recursion      | stack_limit     | stack_limit                    |
| memory         | memory_limit    | memory_limit                   |
| output         | output_limit    | output_limit                   |
| forbidden      | ok              | ok                             |
| fresh_state    | ok              | ok                             |
| worker_exit    | worker_exit     | worker_exit                    |
| deadline       | parent_timeout  | parent_timeout                 |
| pipe_flood     | output_limit    | output_limit                   |
| bad_report     | invalid_report  | invalid_report                 |
| report_version | invalid_report  | invalid_report                 |
| report_case    | invalid_report  | invalid_report                 |
| report_mode    | invalid_report  | invalid_report                 |
| report_config  | invalid_report  | invalid_report                 |
| healthy        | ok              | ok                             |

Fresh-state возвращает `1,1`: два свежих Runtime/Context не разделяют globals.
Ограниченный профиль использует только Eval/JSON intrinsics поверх base objects;
полный Context содержал `performance`, что выявил первый тест. В стенде этот
intrinsic не подключён, Date/random заменены отказом, host network/FS/loader/native
API не регистрируются. Это проверенный fixed profile, не доказанная общая sandbox.

Memory case отказал именно как allocation error, loop — interrupt, recursion —
stack error. Обычный JS exception не выдаётся за срабатывание квоты. Thread cases
также запускаются в disposable child, поэтому нельзя переносить результат на
изолированный поток внутри реального приложения.

## Измерения healthy

10 отдельных supervised invocations на режим, медианы в микросекундах.
Не релизный benchmark; малая выборка и шум нагрузки не обосновывают преимущество режима.

| Метрика              | Process | Thread |
| -------------------- | ------- | ------ |
| vm_wall_us           | 1157.5  | 1204.5 |
| supervised_wall_us   | 5149.5  | 5139.5 |
| launch_wall_us       | 550.5   | 580.5  |
| helper_setup_wall_us | 0.0     | 247.5  |

- vm_wall_us: Runtime/Context setup, bootstrap/eval, error processing и teardown.
  Это не чистое время JS и не CPU time.
- supervised_wall_us: полный parent путь spawn/poll/pipes/validation/reap.
- launch_wall_us: подготовка команды и возврат spawn в parent; child ещё может
  не дойти до entrypoint. Это не время полной готовности worker.
- helper_setup_wall_us: worker entry до executor, в thread mode включает создание
  потока. Ноль означает менее1µs при данной точности, а не отсутствие расходов.
- sampled_vm_bytes: выборка memory_used_size после eval, не peak/RSS. CPU и peak
  RSS остаются null. Разность двух wall метрик не выдаётся за точный startup.

Config: VM allocation8MiB, stack256KiB, interrupt100ms wall, parent deadline2s,
wire stdout/stderr16KiB каждый, value4KiB. Значения из new.md 50MB/100ms не объявлены
проверенным CPU/RSS SLA. Worker-exit — контролируемый exit17, не весь corpus native crashes.

## Проверки и сохранение границ

8 public CLI tests проходят: outcomes, limits, forbidden APIs, fresh state,
parent recovery, identity/config validation и unknown arguments. Clippy all-targets
с -D warnings и fmt проходят. Production normal dependency trees desktop/server
до/после совпали byte-for-byte; source apps/crates/CI scripts не менялся.
В lockfile добавлены только tool и4 внешних packages (rquickjs/core/sys/relative-path),
установленные версии старых packages не обновлялись. rquickjs features: std;
custom allocator/loader/parallel/futures не включены.

Raw observations52 JSON lines: `/tmp/dnd-runtime-spike-report.jsonl` (32 corpus
+20 healthy). Сводка `/tmp/dnd-runtime-spike-summary.json`. Логи targeted иClippy:
`/tmp/dnd-runtime-spike-targeted.log`, `/tmp/dnd-runtime-spike-clippy.log`.
Воспроизведение: команды process/thread all из README, затем10 healthy каждого
режима; абсолютные timings могут отличаться. Версии/случаи/config/outcomes записаны
в каждом JSON report.

## Решение по результату

**Go для следующего проектного среза; production integration пока no-go.**
Можно опираться на проверенные limit APIs, bounded helper lifecycle и fresh VM.
Выбор thread/process в production требует отдельного решения по гарантиям,
Windows/macOS, host callbacks, OS isolation и целевой нагрузке.
Очередь/мультиплексирование, cancellation generations в игре, transactional SDK,
RNG/no-op receipts, offline/Safe Mode, trust/подписи/новый executable package и
canonical replay не реализованы этим инструментом и остаются EV-* задачами.
Полный CI/build и хеш завершённого среза записываются в карточках EV-0.1/0.2;
прохождение инструмента не считается native приёмкой владельца.
