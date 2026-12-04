# Runtime: изоляция, полномочия и доверие

Срез EV-0.3, `t-f2d38670`. План `n-c24c7304fa55` подтверждён агентом по поручению
владельца. Это требования к будущей реализации, **не подтверждение наличия OS
sandbox и не разрешение исполнять пакеты в кампании**. ADR-0063 целиком остаётся
предложением; CLAUDE §9 и существующие декларативные пакеты1/2 не меняются.

Связи: [решения](plugin-evolution-decisions.md),
[контракт исполнения](plugin-runtime-contract.md),
[измеренный стенд](plugin-runtime-spike-report.md),
[каталог проверок](plugin-runtime-security-cases.md).

## Проверенные факты и недостающие механизмы

| Путь                                     | Сейчас                                                                                  | Следствие для executable runtime                                                         |
| ---------------------------------------- | --------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------- |
| CatalogClient/index/package verification | Подпись index проверяется перед parse, package hash/signature перепроверяются и в cache | Это evidence конкретного пути, не универсальный execution grant                          |
| Общие local/file/remote install          | Loader/schema/hash/app/deps, затем обычный intent pipeline                              | Не считать все установленные пакеты криптографически аттестованными                      |
| PluginDto и session precondition         | DTO/hash/ACL/dependencies, без signer/grant provenance                                  | Сервер не доверяет client-флажку signed; нужен отдельный evidence/grant contract         |
| Configured catalog key                   | Проверяет данными настроек; key_id читается из подписанного index                       | Готовый key_id→trusted-key registry не реализован                                        |
| Catalog HTTP get                         | До EV-1.5a: response.bytes(); t-1e0b42c8 добавляет streaming/cache cap                  | Catalog body/cache cap не заменяет общий RSS/HTTP error-body/transport proof             |
| Выдача установленного archive участникам | Пакет доступен для клиента                                                              | server.ts и assets не vault; secrets не кладутся в package/source                        |
| Dev-only rquickjs tool9041d8a            | Fresh VM, fixed corpus, bounded pipes, wall deadline и child lifecycle на Linux         | Не доказаны OS rights isolation, CPU/RSS caps, native crash corpus и остальные платформы |

Код: [catalog](../crates/dnd-net/src/catalog.rs),
[подписи](../crates/dnd-plugin/src/signature.rs),
[local install](../apps/desktop/src-tauri/src/commands/plugins.rs),
[session precondition](../apps/session-server/src/session/plugins.rs),
[выдача установленного пакета](../apps/session-server/src/http/downloads.rs),
[PluginDto](../crates/dnd-protocol/src/plugin.rs).
Это чтение текущих путей, а не новые эксплуатационные тесты. Недостающие gates
отнесены к EV-1.1/1.2/1.3/1.5/6.3/7.3; в этом срезе код не исправляется.

## Активы, противник и границы

Защищаются campaign DB/журнал/receipts, скрытые листы и ассеты, пакеты/оригиналы,
секреты сессии/подписи/ОС, доступность host и других кампаний. Потенциально
недоверенны source bundle, его входы, cache, строки/ошибки/результаты guest и
клиентские запросы. Worker может зависнуть, исчерпать лимит или быть скомпрометирован
через native VM; подпись издателя не исключает дефект или вредоносную логику.

```mermaid
flowchart LR
  Package[Untrusted bundle and input] --> Worker[Isolated guest process]
  Policy[Host policy and platform checks] --> Worker
  Worker --> Broker[Bounded Rust broker]
  Broker --> Authority[Actor and effect validation]
  Authority --> Transaction[Atomic journal projection receipt]
  Transaction --> Viewer[Personal output policy]
  Build[Separate authoring and build toolchain] --> Package
```

1. Guest process не получает CampaignDb, Tauri handle, WS channel, секреты,
   произвольный loader или direct commit_events.
2. Rust broker — единственная граница SDK effects; typed decoding не заменяет
   проверки ACL/read-set/version/namespace/лимитов на всём наборе изменений.
3. Build/Studio toolchain отделён от runtime: проект не может задать shell/hooks,
   которые наследуют полномочия кампании или signer key.
4. View/diagnostics/journal не превращают полное состояние сервера в клиентский
   payload. Client module никогда не становится авторитетом правил.

## Выбор изоляции и launch gate

Для недоверенного native VM целевая граница — **отдельный процесс**. Dedicated
thread допустим внутри него; thread/catch_unwind не заменяют эту границу.
Процесс сам по себе ещё не ограничивает ambient filesystem/network/handles.
Нужен проверенный platform adapter с ограничениями прав и ресурсов.

До любого guest parse/compile/module initialization/eval:

1. Host проверяет package identity, evidence/grant, actor, policy/version и budget.
2. Запускается только выбранный trusted helper, с закрытыми лишними handles/fds,
   очищенным environment и явно заданными stdio/cwd. Raw source не помещается
   в command line/env; helper не выбирается по пути из пакета.
3. Устанавливаются OS restrictions, process-tree lifetime и limits. Parent должен
   иметь проверяемое подтверждение фактического применения policy; одно guest
   сообщение ready или boolean sandboxed не является доказательством.
4. Лишь после успешного gate передаются bounded input/source. Startup failure,
   неизвестный профиль/платформа/версия или невозможность применить policy дают
   отказ executable вызова. Нет fallback в unsandboxed thread/process.

Trusted native bootstrap может быть нужен для установки ограничений, но он не
исполняет source, import hooks или migrations пакета. Нельзя начать guest, а затем
добавить его в job/sandbox. Descendant processes, held pipes, inherited sockets и
parent crash проверяются отдельно. Реализация Linux/Windows/macOS adapters —
EV-1.1 и EV-7.3; здесь отсутствует утверждение об их готовности.

## Четыре независимых основания полномочий

| Основание                   | Что определяет                                           | Чего не доказывает                                        |
| --------------------------- | -------------------------------------------------------- | --------------------------------------------------------- |
| Auth actor/session          | Кто вызвал действие, текущие роль/владение/права         | Не задаётся самим guest/input                             |
| Verified publisher evidence | Какими ключом/контентом/версией подтверждён пакет        | Не разрешает host APIs и не делает скрипт безопасным      |
| Manifest request            | Какие capabilities пакет просит                          | Не является выданным разрешением                          |
| Host-approved grant/policy  | Какие конкретные права разрешены этой кампанией/сервером | Не отменяет per-action ACL, quotas и видимость результата |

Будущий grant связывается с package content hash, API/capability schema/policy
version, principal/campaign scope, выдавшим authority и ограничениями. Нельзя
копировать grant только по plugin id или расширять его после update. Evidence
проверяется host, а не произвольным signed:true из клиента. Формат persistence,
ключи/rotation, offline validation и обновления задаёт EV-1.5; новый grant wire
format здесь не вводится.

Compatibility: ADR-0060 запрещает новые install/update отозванной версии, но не
отключает автоматически установленную. Этот срез не меняет данную семантику.
Новая executable revocation/grant expiry policy требует отдельного решения;
отказ отсутствующей OS protection не означает uninstall старого пакета или
запрет обычных декларативных сценариев.

## Базовый профиль capabilities

| Capability / канал                                             | Policy baseline                                                                 | Enforcement / следующий контракт                                               |
| -------------------------------------------------------------- | ------------------------------------------------------------------------------- | ------------------------------------------------------------------------------ |
| Data input                                                     | Immutable bounded serialized view; guest получает копию, не shared Rust pointer | Namespace/read-authority от host, deep/size/type validation                    |
| Прямое чтение скрытого state                                   | Для недоверенного baseline denied                                               | Нужен отдельный reviewed server-system principal/узкий broker operation        |
| Dice/RNG                                                       | Только будущий validated broker; не Date/Math.random/host seed                  | EV-1.2/1.4: budget/audit/attempt semantics                                     |
| Campaign store                                                 | Только staged namespaced delta с read-your-writes и tombstones                  | EV-3.1/1.2, одна transaction, не raw SQLite                                    |
| Cache                                                          | Восстановимые derived hints, без влияния на исход правил                        | Namespace/cross-campaign policy, не oracle скрытого состояния                  |
| Journal/diagnostics/return                                     | Bounded data с разрешённым audience/output channel                              | Arbitrary trusted-system diagnostics не отправляются игроку автоматически      |
| Network/external filesystem/raw RPC/process/native modules/FFI | Denied; нет ambient authority                                                   | Future capability только через новый versioned contract и host broker          |
| TS/JS module loading                                           | Validated content-addressed allowlist из pinned package                         | Нет native modules, remote imports, path traversal и untrusted bytecode        |
| Timers/Promise jobs/microtasks/WeakRef/shared memory           | Не предоставляются baseline до отдельного lifecycle/determinism contract        | Interrupt сам по себе не лимитирует host callback или job queue                |
| Dynamic code внутри VM                                         | Не получает новых полномочий и не обходит quotas                                | Удаление global eval/Function не считается полным запретом всех compiler paths |

Freeze/deep readonly — удобство API, не замена serialized boundary и проверкам
Rust. Getters/proxies/cycles/BigInt/NaN/Infinity и глубокие структуры не должны
вызвать неограниченные conversion allocations до byte cap. Guest callbacks не
имеют права reenter engine или коммитить вложенный submit посреди batch.

## Скрытые данные и output channels

Actor-limited view — верхняя граница, а не автоматическая передача всего, что
видит caller. Сам вызов от GM не выдаёт guest полный GM snapshot. Если разрешён
произвольный публичный output, входной view ограничен публичными данными.
Private-read контекст не получает произвольных публичных output/effect channels:
их audience ограничен теми, кому доступны входы. Пересечение границы возможно
только через отдельную проверенную семантику Rust broker, а не произвольное число
или имя, выбранное скриптом после чтения секрета.

Server-system
код, которому действительно нужны скрытые параметры, требует отдельного trust
решения: минимальные broker operations либо явное включение privileged system
кода в trusted computing base. Подпись сама этот переход не выполняет.

Если произвольный guest получил hidden state, он может закодировать его даже в
допустимое публичное имя/число/время ответа. Typed schema и sanitization не дают
автоматической noninterference. Нельзя обещать, что нынешний filter_for_players
без нового контракта безопасно отфильтрует arbitrary custom payload.

Для каждого SDK operation задаются read scope, effect scope и output audience.
Privileged arbitrary return/error/journal остаются host/GM-only; публичные факты
производит Rust по заранее проверенной семантике. И это не является общим
доказательством отсутствия covert channels у произвольного privileged кода.
Cross-campaign authority не выдаётся вообще. Кейсы CAP/PRIV каталога проверяют
фактические snapshot/events/errors/derived/cache/reconnect payloads.

## Quotas и жизненный цикл

Policy должна содержать version и конкретные ненулевые бюджеты каждого
предоставленного механизма. Неизвестный/отсутствующий обязательный budget — отказ.
Числа стенда (8MiB VM,256KiB stack,100ms interrupt,2s parent,16KiB pipe) — reference
research config, не production defaults/SLA.

| Бюджет                               | Что требуется отличать                                                                |
| ------------------------------------ | ------------------------------------------------------------------------------------- |
| Wall deadline                        | Host clock + независимый supervisor deadline, включает stuck callbacks                |
| CPU time                             | OS accounting/enforcement; elapsed wall не подставляется вместо него                  |
| Guest heap / host allocations / RSS  | Три разных области; VM setter не ограничивает Rust buffers и весь process             |
| Stack                                | Guest и host/serialization recursion, не только JS recursive calls                    |
| Input/source/wire/result/store delta | Cumulative bytes/depth/count до parse/conversion/commit, stdout и stderr тоже bounded |
| Queue/workers/restarts               | Per invocation + campaign + global admission, backpressure и crash budget             |
| Callbacks/steps/jobs                 | Время/количество/размер, cancellation и запрет unbounded reentrancy                   |

Research null CPU/RSS остаётся допустимым только в research report. Production
profile, требующий ограничения, не стартует, если adapter не умеет его обеспечить.
Queue saturation не запускает неограниченные новые workers. Crashes/timeout не
вызывают бесконечный restart loop; cooldown/admission и supervisor shutdown
учитывают все descendants и pending replies.

Late response проверяется по invocation/generation/package/read-set/actor
capability и отбрасывается после cancel/upgrade/restart/смены прав. Staged effects
не видны миру до единого commit; unexpected host exception не выдаётся за обычный
semantic rejection с теми же retry promises.

ACK lost после commit → durable recall. Unknown commit result → сначала
reconciliation по receipt/DB, а не слепое повторное выполнение guest. No-op
completion и RNG failed-attempt policy ещё реализуются по отдельным EV-2.2/1.4.
Safe Mode запрещает все guest hooks уже до load/pending materialization/migration;
исторический replay не вызывает guest. Пакеты и raw данные при отказе не стираются.

## Platform evidence и границы доказанного

- [Linux seccomp](https://docs.kernel.org/userspace-api/seccomp_filter.html)
  фильтрует syscalls; документация ядра прямо отличает это от полной sandbox.
  Вывод для реализации: отдельная policy filesystem/network/handles/process tree
  и probe фактических ограничений, а не один успешно вызванный setter.
- [Windows Job Objects](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects)
  управляют группами процессов и resource limits. Это отдельная часть будущего
  adapter, не автоматическое доказательство отсутствия доступа к файлам/сети.
- [Apple App Sandbox](https://developer.apple.com/documentation/security/app-sandbox)
  ограничивает ресурсы через entitlements. Допустимая helper packaging/entitlement
  конфигурация и native проверки остаются отдельной работой macOS.
- [Rust Command](https://doc.rust-lang.org/std/process/struct.Command.html)
  по умолчанию наследует environment/cwd/stdio. Конфигурация наследования — явная
  обязанность launcher, не свойство отдельного процесса само по себе.

Источники проверены 2026-12-01. Это основания для требований; OS adapters не
установлены и их гарантии здесь не измерялись. Текущий доказанный набор ограничен
[стендом9041d8a](plugin-runtime-spike-report.md). [Каталог adversarial cases](plugin-runtime-security-cases.md)
помечает, какие проверки предстоят до executable activation.

## Первый implementation gate: EV-1.5a

Подкарточка `t-1e0b42c8`, план `n-2fc26f7308a8`: ограничены успешные HTTP тела
каталога (index/signature/package) и чтение package cache. Общий bounded reader
переиспользует прежнюю policy session package download; статус, ошибки и
hash/signature остаются у callers. Default caps16MiB/4KiB/256MiB, явно настраиваемые
через Rust CatalogLimits. Это частичное закрытие IO-02, не execution trust grant,
OS sandbox и не общий лимит всех HTTP/asset/export/error responses.

## Второй implementation gate: EV-1.1

Подкарточка `t-de953dca`, план `n-3a8e50012c7f` (вариант host-infra-first). Реализован
[`dnd-plugin-host`](../crates/dnd-plugin-host/README.md): одноразовый helper-процесс на
вызов, `env_clear`, отдельная process group, ограниченные кадры в обе стороны, fencing
по attempt/generation/package hash/input hash, bounded admission с backpressure и
cooldown, обязательные бюджеты. Отдельно проверено, что потомок, удерживающий pipe, не
подвешивает хост — он даёт `invalid_report` через ограниченную паузу.

Что этот gate **не** даёт: OS-ограничений прав и завершения дерева процессов. Поэтому
запускается только `ExecutionTrust::InternalFixtures`, а конструктора для недоверенного
пакета нет. Следующий шаг изоляции (rlimits, закрытие fd, подтверждаемый probe,
tree kill) — `EV-1.1b`; только он может открыть `Untrusted`-исполнение и то лишь вместе
с seccomp/landlock и grant-контрактом EV-1.5. До этого product activation остаётся
no-go, а пакеты1/2/3 — декларативными.

## Бюджет накопления SDK

[ADR-0068](adr/0068-sdk-effect-budgets.md), `t-92b63c64` / `t-a8407283`: обязательные
effect_count/bytes ограничивают все mutating calls до накопления, shared bounded
encoder ограничивает JSON report до stdout, request3 проверяется до Runtime. Borrowed
CString boundary записывает poison при отказе UTF8/cap; consuming extraction не клонирует
batch. Parent отдельно проверяет конечный batch, cumulative overwritten calls считает
helper. Это logical wire budget, не измерение общего RSS/allocator/VM flattening и
не ограничение standalone Overlay. InternalFixtures-only и OS/grant gates сохраняются.
