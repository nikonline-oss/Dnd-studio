# Исполняемые плагины: технический контракт для исследования

Статус: **проект EV-0.1, не принятый протокол/API**. Дата: 2026-12-01.
Основание — [ADR-0063](adr/0063-hybrid-executable-plugins.md) и
[план Evolution](plugin-evolution-plan.md). Инвентарь, void/Owner и приоритет
программы согласованы отдельно в [журнале решений](plugin-evolution-decisions.md).

## Проверенная исходная граница

| Путь                          | Что уже делает                                                                                 | Что нельзя считать доказанным                                       |
| ----------------------------- | ---------------------------------------------------------------------------------------------- | ------------------------------------------------------------------- |
| CampaignEngine::recall_intent | Проверяет hash и recent cache, затем accepted receipt из event_log                             | Durable rejection или receipt для пустого batch                     |
| submit_recording              | recall → stamped time → apply_traced → commit → recent outcome                                 | Откат уже использованного RNG при отказе commit                     |
| commit                        | SQL-проекция и event_log до evolve/уведомлений                                                 | Безопасность произвольного Vec<Event>, пришедшего от JS             |
| SessionTask::submit           | Перед install I/O проверяет recall, проверяет пакет/права, фильтрует результат перед broadcast | Независимый Tauri-only путь запуска guest                           |
| materialize_pending           | Заново оценивает ещё не projected intent на свежем state; original envelope сохраняется        | Исторический replay либо разрешение повторно запускать random guest |
| LocalServer::open_safe        | Сейчас обычное open/materialize_pending, затем enter_safe_mode                                 | Отсутствие guest execution до Safe Mode после добавления runtime    |

Пути: [engine](../crates/dnd-db/src/engine.rs),
[event log](../crates/dnd-db/src/campaign/event_log.rs),
[EventBatch](../crates/dnd-protocol/src/event.rs),
[local server](../apps/desktop/src-tauri/src/local_server.rs),
[session execution](../apps/session-server/src/session/execution.rs).
Эти наблюдения получены чтением кода. Новые executable сценарии пока не тестировались.

### RNG и пустой результат

`GameRng` предоставляет `next_u64(&mut self)`, без transaction/rewind API.
`apply_traced` использует его до DB commit. Существующий тест ошибки записи
вызывает `commit_events([Redacted])` без броска; он доказывает неизменность
state/seq, но не RNG rollback. Повтор **принятого** броска уже проверяется отдельно.
Источник: [engine tests](../crates/dnd-db/tests/engine.rs) и
[RNG trait](../crates/dnd-game-core/src/rng.rs).

Для нового runtime требуется выбрать семантику **непринятой попытки**:
новая случайность при retry, попытка с сохранённой randomness transcript либо
другая обоснованная схема. Это техническая развилка, а не исправление текущего
RNG без согласования. Нельзя обещать откат OS CSPRNG. Client timestamps/intent IDs
не используются как публично вычисляемый seed.

Пустой EventBatch имеет last_seq=seq−1. Accepted receipt сейчас выводится из
строк event_log, которых у пустого результата нет. Для executable no-op
(например dead PC → return) нужны отдельная durable completion receipt либо
согласованный completion fact; искусственно менять sheet ради записи нельзя.
Нужен сценарий no-op → restart → retry с host invocation count=1.

## Предлагаемое разделение модулей

```mermaid
flowchart LR
  UI[Desktop / remote client] --> Entry[Authenticated intent ingress]
  Entry --> Coordinator[Shared authoritative coordinator]
  Coordinator --> Recall[Receipt and payload hash]
  Recall --> Host[Bounded guest executor]
  Host --> Plan[Untrusted staged effects]
  Plan --> Validate[Pure validation and rule resolution]
  Validate --> Commit[One DB transaction]
  Commit --> Projection[Memory projection]
  Projection --> View[Personal visibility and broadcast]
```

Это предложение границ, не существующий новый entrypoint.

- `dnd-game-core` сохраняет чистоту и существующие dependency boundaries.
  JS execution, очередь, clock, loader и DB I/O туда не добавляются.
- Runtime executor знает VM, immutable input, разрешённый SDK и quotas. Он
  не получает CampaignDb, Tauri handle, WS channel или возможность commit_events.
- Общий coordinator для local/session-server владеет attempt lifecycle,
  authority/receipt checks и передачей staged result на чистую проверку.
  Его точное место/новый crate определяются после EV-0.2, без двух реализаций.
- Package loader продолжает отвечать за whitelist/schema/signature/hash/deps;
  runtime не загружает произвольные файлы или native modules по запросу guest.
  JS source bundle и engine bytecode — разные артефакты: недоверенный QuickJS
  bytecode не принимается. Его формат связан с версией движка, а загрузка не
  выполняет security validation по [manual §3.4.5](https://bellard.org/quickjs/quickjs.html#Script-evaluation).
- SDK types, runtime conversion и core effect validation имеют один контракт;
  plugin-specific HP/AC/nat1/20 остаются в системном плагине.

Нельзя обойти существующий pipeline новым invoke, принимающим доверенный Event[].
Нельзя последовательно вызвать обычный submit для каждого SDK effect и выдать
это за одну атомарную операцию. Сохраняются стадии ADR-0052, включая cleanup,
resume, items/rules view, предел раундов и отмену зависших ожиданий.

## Фазы одного вызова

1. Получить actor от аутентифицированного local/session контекста. Структурно
   проверить original intent; client не задаёт себе actor/capabilities.
2. Выполнить recall до package I/O и guest execution. Accepted retry возвращает
   прежний результат даже после удаления/обновления пакета. Reused ID с другим
   hash отклоняется. Legacy PayloadHash bytes `(expected_version,intent)` сохраняются;
   actor и stamped timestamp не становятся их частью незаметно.
3. Проверить разрешённый entrypoint/package content hash/API/generation, права,
   формат и Safe Mode. Пакет/entrypoint/input явно идентифицируются новым intent
   контрактом; нельзя привязать старый ID к новому коду после upgrade.
4. Выдать invocation/attempt generation, неизменяемые входные данные и read-set
   versions. Решить policy сериализации: удерживать bounded campaign execution
   slot либо перепроверять read-set/authority/package generation после await.
5. Выполнить guest с ограничениями. Все store writes, journal records и эффекты
   накапливаются в overlay. SDK get после set видит свою запись; tombstones,
   namespace, quota и reference checks определены. Host result остаётся недоверенным.
6. Отклонить late/cancelled/stale generation result. Чисто проверить **весь** набор
   effects, права/версии/ссылки/лимиты и resolution stages, не частичную его часть.
7. Зафиксировать events, projection, authoritative store changes, audit и receipt
   одной транзакцией. Для no-op сохраняется согласованная durable completion.
   После commit failure не остаётся принятого результата; RNG attempt policy —
   отдельно по выбранной модели, без обещания несуществующего rollback.
8. Только после commit обновить memory и выдать actor outcome/personal events.
   ACK lost после commit → следующий retry идёт через recall, без повторного guest.

### Предлагаемые внутренние сообщения

Это описание требований; имена/поля ещё не Rust/TS bindings.

| Сообщение   | Требуемые сведения                                                                                                                                               |
| ----------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Invocation  | invocation/attempt ID, generation, original intent/hash, package content identity/API/entrypoint, validated input, immutable allowed view, read versions, budget |
| GuestResult | Те же invocation/generation; staged store delta/effects/journal records и проверяемые RNG audit references; без произвольного доверенного Event[]                |
| Completion  | Accepted outcome и durable receipt либо semantic rejection/transport failure; причины и retry semantics различаются                                              |

Actor/read authority проверяется внутри host boundary. Скрытые поля, необходимые
системным правилам, не становятся автоматически доступными клиенту через guest
return/error/journal payload. Ошибки, deltas и derived values проходят ту же
visibility policy, что snapshot. Размеры всех сообщений ограничены до parse/commit.

## VM state, сбои и восстановление

Fresh realm per invocation — рекомендуемая исходная модель для исследования.
Переиспользуемый module heap с top-level counters/closures иначе становится
несохранённым игровым состоянием. Альтернатива требует явно версионируемого
состояния и доказуемого reset/recovery; она не возникает как оптимизация незаметно.

| Событие                                            | Необходимое поведение / acceptance                                                                        |
| -------------------------------------------------- | --------------------------------------------------------------------------------------------------------- |
| Guest exception/timeout                            | Никаких частичных store/effect commits; outcome по согласованному error contract                          |
| Memory/stack/output quota                          | Ограниченный отказ, parent recovery и следующий исправный invocation; измеряются реальные гарантии        |
| Cancel / host restart / package generation changed | Старый result не принимается; явная cancellation и fencing                                                |
| DB fault до commit                                 | State/seq/receipt unchanged; RNG draw count и retry transcript проверяются отдельно                       |
| Commit успешен, ACK потерян                        | Повтор не запускает guest и возвращает durable outcome                                                    |
| Rejection                                          | Сейчас только recent cache, не обещать сохранение после restart без нового контракта                      |
| Исторический replay                                | Применяет сохранённые facts/rolls, не исполняет скрипт новой/старой версии                                |
| Offline materialization                            | Отдельная policy допустимых executable intents; provisional view не производит второй авторитетный эффект |
| Safe Mode open                                     | Host invocation count=0 уже на load/pending materialization; package/runtime/disk не стираются            |

## Совместимость и baseline для будущего кода

| Существующее основание                                   | Обязательная регрессия                                                                                                        |
| -------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------- |
| package formats1/2, manifest.json, строгий ZIP whitelist | Старые пакеты читаются как прежде; executable package version/feature отдельно согласуется, номер2 не переопределяется        |
| pack_directory sorted/fixed timestamp                    | Повторная сборка тех же допустимых исходников даёт прежнюю identity; executable artifact reproducibility проверяется отдельно |
| install package DTO equality + app/deps/ACL              | Нельзя подменить загруженный пакет; retry после отсутствия bytes не переустанавливает принятый пакет                          |
| canonical payload hash и durable receipts                | Legacy fixtures неизменны; новый executable payload pinned к content hash                                                     |
| сохранённый runtime version                              | Старые pending actions читаются, future/corrupt runtime fail-closed, не пустой default                                        |
| actor-specific visibility                                | Hidden fields отсутствуют в snapshot/events/errors/guest records и после reconnect                                            |

Existing test entrypoints:
[engine](../crates/dnd-db/tests/engine.rs),
[runtime store](../crates/dnd-db/tests/runtime_store.rs),
[package](../crates/dnd-plugin/tests/package.rs),
[malicious packages](../crates/dnd-plugin/tests/malicious.rs),
[compatibility](../crates/dnd-plugin/tests/compat.rs),
[bundled plugins](../crates/dnd-plugin/tests/bundled.rs),
[server install/retry](../apps/session-server/tests/server.rs).
Тесты новых executable гарантий ещё нужно написать в согласованных срезах;
существующий зелёный baseline их не доказывает.

## Исследовательский стенд EV-0.2: результат до интеграции

Сравнить отдельный thread и дочерний process, используя одинаковый corpus:
healthy/exception, loop, recursion, memory, output flood, forbidden APIs, repeated
module state, queue overflow, timeout/cancel/restart и late result. Отдельно
проверить allocator features, interrupt behaviour, host callback blocking и
parent recovery. Измерять latency/peak memory/startup/cleanup и указывать платформу.

100 ms / 50 MB из new.md — кандидаты budget, не обещанные CPU/RSS guarantees.
Wall deadline, VM allocation limit, process RSS и CPU time — разные метрики.
Отдельный process даёт иную границу сбоя, но сам по себе ещё не OS sandbox.
Итог — отчёт, reproducible commands/corpus, resource/portability matrix и go/no-go;
ни production activation, ни новый DB pipeline не входят в исследовательский срез.

## Проверенные внешние основания

- API `set_memory_limit`, `set_max_stack_size`, `set_interrupt_handler` описаны в
  [rquickjs Runtime](https://docs.rs/rquickjs/0.15.0/rquickjs/struct.Runtime.html).
  Документация предупреждает: memory limit не действует при custom allocator,
  включая rust-alloc/allocator features. Это необходимо проверить на выбранной
  конфигурации, а не считать вызов setter достаточным.
- Interrupt callback и memory/stack controls присутствуют в
  [QuickJS C API](https://bellard.org/quickjs/quickjs.html#Memory-handling).
  Вывод для нашего проекта: нужны проверки host callbacks и parent deadline,
  документированного механизма недостаточно для обещания полного CPU/RSS sandbox.
- [Rust catch_unwind](https://doc.rust-lang.org/std/panic/fn.catch_unwind.html)
  перехватывает unwind, но не process abort. Вывод: thread+catch_unwind нельзя
  объявить гарантией выживания процесса при любом native сбое.

Источники проверены 2026-12-01. На этапе исходной подготовки зависимость
ещё не была добавлена; позднее `9041d8a` добавил rquickjs только dev-only tool.
Дальнейшие выборы оформляются техническим уведомлением и отчётом EV-0.2/0.3;
исследование сохраняет отдельно согласованные решения по инвентарю/void.

## Результат подготовки 2026-12-01

На исходной базе `831ba5c` выполнены существующие suites:

- `cargo test -p dnd-db --test engine --test runtime_store --locked`:
  8 engine + 3 runtime store, всего 11 passed.
- `cargo test -p dnd-plugin --locked`: 51 passed (unit/package/malicious/compat/
  bundled/character templates/themes).

Логи: `/tmp/dnd-evolution-contract-baseline.log` и
`/tmp/dnd-evolution-contract-plugin-baseline.log`. Это исторический baseline исходной подготовки:
стенд позднее завершён в `9041d8a`, а новые no-op/RNG failure guarantees и native
runtime по-прежнему не реализованы.
Дополнительно проверены форматирование, локальные ссылки и данные/зависимости доски.

Техническую базу подтвердил агент-рецензент по поручению владельца в
`n-1bf0295a81b8`; замечание о недоверенном bytecode учтено. Ответ не принимает
ADR целиком и не разрешает
автоматически подключить executor к кампании. Три продуктовых варианта позднее
согласованы отдельными делегированными ответами в журнале решений. Этот
промежуточный этап завершился в `9041d8a`: EV-0.1/0.2 verify, общий CI 743/1270/16 + build
pass. [Отчёт стенда](plugin-runtime-spike-report.md) ограничивает измеренные
гарантии; он не является полным CI будущего production runtime.

## Модель безопасности EV-0.3

[Изоляция и capabilities](plugin-runtime-security.md) определяют process/OS
gates, grant/evidence, парные read/output scopes, quotas и fail-closed recovery.
[Adversarial catalogue](plugin-runtime-security-cases.md) связывает требования
со следующими EV задачами; он не объявляется выполненным security test suite.

## Реализованный подсрез EV-1.1: host infrastructure

`t-de953dca` по `n-3a8e50012c7f` (выбран вариант host-infra-first, продолжение
классифицируется в контракте как отдельный `EV-1.1b` для OS-прав). Крейт
[`crates/dnd-plugin-host`](../crates/dnd-plugin-host/README.md) и бинарник
`dnd-plugin-helper` реализуют границу «один одноразовый процесс на вызов»:

- helper получает `env_clear`, `cwd` во временной папке, явные stdio и собственную
  process group; исходник передаётся кадром по stdin, не через argv/env;
- один кадр запроса и один кадр отчёта ограничены байтами; результат сверяется по
  attempt, generation, хэшу пакета и хэшу входа, поэтому поздний или чужой отчёт
  отклоняется (`stale_result`);
- guest-отказы (interrupt, memory, stack, output, exception) отличаются от сбоя
  helper (`worker_exit`, `invalid_report`) и от отказа хоста (`backpressure`,
  `cooldown`, `cancelled`, `deadline`, `unsupported_platform`);
- admission ограничен на кампанию и глобально; переполнение — отказ, а не
  безлимитный spawn; повторные падения helper дают cooldown **этой кампании**, не
  останавливая остальные;
- бюджеты обязательны: отсутствующий или нулевой лимит отклоняет политику, а не
  подставляет default; supervision deadline обязан превышать guest wall не меньше
  чем на 100 мс;
- кадр запроса пишется отдельным потоком под тем же deadline, поэтому helper, не
  читающий stdin, не блокирует вызывающего; переполнение stderr только усекает
  диагностику, а `host_error` самого helper учитывается в restart-бюджете.

Границы и честно названные пробелы: OS-ограничений прав нет (workspace запрещает
`unsafe`, `libc` не добавлен), поэтому запускается только `ExecutionTrust::InternalFixtures`
— конструктора для недоверенного пакета не существует. Убийства дерева процессов нет:
если посторонний helper оставит потомка с открытым stdout, хост вернёт
`invalid_report` через `READER_GRACE`, а не зависнет. Prelude SDK v0 уже исполняется
в helper'е (EV-1.2, ADR-0067): guest получает замороженный `view`, читает свой
store-namespace и stage'ит записи, а хост возвращает проверенный batch. Commit эффектов
(EV-1.3), RNG/dice (EV-1.4), wiring пакета format3 и Safe Mode (EV-1.5) не входят.
Windows/macOS отвечают `unsupported_platform` без fallback. ADR-0063 не принят,
CLAUDE.md §9 не изменён по существу: продукт по-прежнему не исполняет код плагинов.
