# Runtime security: adversarial acceptance catalogue

EV-0.3, требования к будущим public/integration/native tests по
[модели безопасности](plugin-runtime-security.md). Это **не новые выполненные
тесты** и не проверка текста документа. Для каждого будущего среза case ID
связывается с реальным тестом/командой/fixture/результатом в карточке.

Статусы доказательств: measured — наблюдалось в stand9041d8a; partial — показан
только ограниченный fixed-corpus фрагмент; required — до реализации ещё нет
доказательства. Физическая/native приёмка и другие платформы отдельно.

| ID       | Вход/атака                                                                           | Наблюдаемый критерий                                                                                     | Ответственная задача / evidence                                                                                        |
| -------- | ------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| CAP-01   | Поддельный actor/campaign/plugin namespace, чужие IDs                                | Authority определяется host; нет чтения/записи чужой кампании и grant reuse                              | EV-1.2/1.3/3.1, required                                                                                               |
| CAP-02   | Update запрашивает новые permissions, тот же plugin id с новым hash/API              | Старый grant не расширяется и не переносится на новый content; approval version/scope проверены          | EV-1.5/6.3, required                                                                                                   |
| CAP-03   | Изменение cache/source между проверкой и запуском, неизвестный key/schema/capability | Pinned bytes/hash/evidence; неизвестное denied, client signed:true не достаточно                         | EV-1.5/6.3, required                                                                                                   |
| CAP-04   | Catalog revocation/rotation, установленный legacy package                            | Сохранена семантика ADR0060; нет неявного удаления/auto-disable из-за новой policy                       | EV-1.5/6.3, required                                                                                                   |
| PRIV-01  | Чужой hidden sheet/secret → guest return/error/journal/public label                  | Untrusted baseline не получает forbidden input; payload игрока и reconnect/cache не содержат secret      | EV-1.2/1.3/7.3, required                                                                                               |
| PRIV-02  | Privileged system guest кодирует hidden data в допустимый typed output               | Нет ложной гарантии generic sanitizer; проверены явные read/output scopes и TCB policy                   | EV-1.2/7.3, required                                                                                                   |
| PRIV-03  | Package/server.ts содержит предполагаемый secret                                     | Secret не попадает в package/build output; downloaded package не получает execution grant                | EV-1.5/6.2/6.3, required                                                                                               |
| IO-01    | Getters/proxies/cycles/BigInt/NaN/Infinity/deep arrays/oversized strings             | Bounded decoding/conversion до allocation explosion, нет guest callback reentry или partial effects      | EV-1.2/1.3, required                                                                                                   |
| IO-02    | Большой network response до package hash/signature                                   | Streaming/cumulative byte cap до response allocation; loader cap не выдаётся за network cap              | EV-1.5/6.3, required                                                                                                   |
| IO-03    | Source import traversal/native module/untrusted bytecode                             | Allowlist/pinned source only; файл/модуль вне package не открывается и не исполняется                    | EV-1.1/1.5, required                                                                                                   |
| VM-01    | Loop/recursion/heap allocation                                                       | Отдельные interrupt/stack/memory outcomes; следующий healthy в том же parent работает                    | EV-0.2 partial measured: fixed source, Linux, VM limits                                                                |
| VM-02    | Изменение global/closure/prototype/module state между вызовами                       | Fresh realm; no shared handles, первый результат не влияет на второй                                     | EV-0.2 fresh-state measured; полный SDK required EV-1.1/1.2                                                            |
| VM-03    | Date/random/performance/timers/async jobs/WeakRef/shared memory                      | Только approved intrinsics/APIs; запрещённый nondeterminism и jobs не активируются                       | EV-0.2 partial: узкий profile; EV-1.1/1.2 required                                                                     |
| CB-01    | Blocking/reentrant callback, nested actions, Promise/microtask flood                 | Supervisor deadline и callback budget; нет nested commit/lock deadlock/unbounded job queue               | EV-1.1/1.2/1.3, required                                                                                               |
| LIFE-01  | Guest запускается до OS policy, наследует env/fds/sockets, descendant держит pipes   | Нет guest до подтверждённого gate; process tree и все pipe readers завершаются после cancel/shutdown     | EV-1.1/7.3, required; stand bounded pipe/reap partial                                                                  |
| LIFE-02  | Cancel/restart/role/package/read-set change во время await                           | Late/forged reply fenced; нет effect от старой generation или чужого invocation                          | EV-1.1/1.3, required; stand case/mode/config partial                                                                   |
| LIFE-03  | Worker abort/native fault/OOM/parent crash                                           | Host/application и другие кампании сохраняют согласованное состояние; дерево helper завершено            | EV-1.1/7.3, required; exit17 не доказательство native crash survival                                                   |
| QUOTA-01 | Global/per-campaign очередь, bytes/result/store flood, restart storm                 | Bounded admission/backpressure/cooldown; ресурсы другой кампании доступны, partial batch отсутствует     | EV-1.1/1.2/7.3, required                                                                                               |
| QUOTA-02 | VM memory нижеRSS, CPU vswall, host serialization buffer, unsupported platform cap   | Отдельные counters/enforcement; mandatory unavailable→denied, null не превращается в false pass          | EV-1.1/7.3, required                                                                                                   |
| WIRE-01  | Malformed/mismatched version/case/mode/config/extra fields/oversized pipe            | Reject до доверенного использования; следующий healthy после faults в том же parent                      | EV-0.2 partial: malformed/version/case/mode/config/pipe measured; extra fields и production broker required EV-1.1/1.3 |
| REC-01   | Safe Mode с executable pending/migration/module hooks                                | Guest count=0 до materialization; raw read/edit/export возможны, normal reopen не потерял пакеты/runtime | EV-1.1/1.3/7.3, required                                                                                               |
| REC-02   | Commit accepted, ACK lost / DB error с неизвестным результатом                       | Receipt-first reconciliation, не слепой rerun; нет двойных effects/dice/audit                            | EV-1.3/1.4/2.2, required                                                                                               |
| REC-03   | Успех без событий, restart/cache expiry/retry                                        | Durable completion, host invocation count=1, без выдуманной правки sheet                                 | EV-2.2/1.3, required                                                                                                   |
| REC-04   | RNG draw, DB fault/timeout, retry непринятой попытки                                 | Counting-RNG и outcome соответствуют согласованной attempt policy; OS RNG rollback не обещается          | EV-1.4/2.2, required                                                                                                   |
| REC-05   | Historical replay с новым/удалённым package, offline provisional intent              | Replay не исполняет guest, нет двойного authoritative эффекта, pinned historical state читается          | EV-1.3/2.3/2.6/7.3, required                                                                                           |

## Как принимать реализацию

- Проверять фактические payload/DB/receipt/host counts и cleanup, не только сообщение
  UI об ошибке. Snapshot/events/error/derived/reconnect/cache рассматриваются вместе.
- Негативные тесты обязаны отличать ожидаемый отказ от аварии runner. Например,
  произвольный exception не выдаётся за срабатывание memory/stack quota.
- Уровень утверждения соответствует выполненному эксперименту. Fixed corpus без
  SDK/OS integration не закрывает CAP/PRIV/CB/REC целиком.
- Native Linux/Windows/macOS suites фиксируют policy/config/OS и результат каждого
  case. Неизвестный/unsupported обязательный механизм сохраняет production no-go.
- Конкретные лимиты, grant schema, error codes, lifetime/backpressure и API shape
  выбираются в соответствующих code plans. Каталог не вводит их скрыто через tests.

Существующий baseline743 Rust/1270 frontend/16 workboard на9041d8a относится к
старому приложению и исследовательскому инструменту. Он не становится зелёным
security corpus будущего PluginHost от публикации этого каталога.
