# dnd-plugin-host

Изолированный хост исполняемых плагинов: один одноразовый helper-процесс на вызов,
обязательные бюджеты, ограниченная очередь допуска, fencing поздних результатов и
структурированные ошибки.

Контракт и границы — [runtime security](../../docs/plugin-runtime-security.md),
[контракт исполнения](../../docs/plugin-runtime-contract.md),
[ADR-0063](../../docs/adr/0063-hybrid-executable-plugins.md) (остаётся предложением).

**Внутренних зависимостей нет:** крейт не знает `dnd-protocol`, `dnd-db`, `dnd-game-core`
и Tauri. Это механизм, а не соглашение: helper не может дотянуться до кампании, БД,
IPC или пути коммита.

## Что делает

- `Host::invoke` запускает helper, пишет один ограниченный кадр запроса и читает один
  ограниченный кадр отчёта. Запись идёт отдельным потоком под тем же deadline: helper,
  который не читает stdin, не блокирует вызывающего.
- Guest-отказы (`interrupt`, `memory_limit`, `stack_limit`, `output_limit`,
  `guest_exception`) — успешная супервизия: хост остаётся рабочим, следующий вызов идёт в
  свежем realm.
- `backpressure`, `cooldown`, `cancelled`, `deadline`, `helper_unavailable`,
  `invalid_report`, `stale_result` — `HostError` со стабильным `code()`.
- Очередь допуска ограничена на кампанию и глобально; переполнение — отказ, не
  безлимитный spawn. Повторные падения helper исчерпывают restart-бюджет **этой кампании**
  и дают ей cooldown, не останавливая другие кампании.
- Переполнение stderr только усекает диагностику; классификацию результата оно не меняет.
  Переполнение stdout или отказ самого движка helper (`host_error`) — сбой helper, а не
  guest-отказ, и учитывается в restart-бюджете.

## Границы этого среза

```
crates/dnd-plugin-host/
  src/budget.rs      обязательные бюджеты; отсутствующий лимит — отказ
  src/profile.rs     фиксированный deny-all JS-профиль (eval+JSON, Date/Math.random отклоняются)
  src/bridge.rs      borrowed String/CString boundary, cap/UTF8 refusal с Rust poison
  src/encoding.rs    общий bounded JSON counting/Vec writer
  src/frame.rs       один кадр в каждую сторону: u64 BE длина + JSON
  src/fencing.rs     attempt/generation/package hash/input hash, которые helper обязан вернуть
  src/admission.rs   слоты на кампанию и глобально, restart-бюджет и cooldown
  src/host.rs        spawn, env_clear, отдельная process group, deadline, cancel, bounded readers
  src/worker.rs      helper-сторона: свежий Runtime/Context на вызов
  src/store.rs       staged ctx.store overlay (read-your-writes, tombstone, квоты), cache reexport
  src/store/cache.rs derived hints: TTL по времени, LRU по очереди обращений
  src/sdk.rs         стабильный фасад Prelude SDK v0
  src/sdk/effects.rs типы эффектов и tagged wire codec (set/null отдельно от delete)
  src/sdk/state.rs   Rust-состояние вызова и закрытый bridge dispatch
  src/sdk/limits.rs  cumulative count/bytes всех mutating SDK calls
  src/sdk/validation.rs общие валидаторы journal/cache и полного batch
  sdk/prelude.d.ts   типы SDK для автора плагина (источник истины, ADR-0067)
  src/bin/          бинарник dnd-plugin-helper
```

Чего здесь **нет** и почему:

- **OS-ограничений прав** (rlimits, seccomp/landlock, закрытие унаследованных fd). Workspace
  запрещает `unsafe`, а `libc` не добавлен, поэтому запускается только внутренняя фикстура
  (`ExecutionTrust::InternalFixtures`). Конструктора для недоверенного пакета нет вообще:
  тип не позволяет выразить «запусти это», пока нет grant и OS-права. Пользовательские пакеты
  остаются декларативными, CLAUDE.md §9 не меняется.
- **Убийства дерева процессов.** Helper получает свою process group (`process_group(0)`),
  но `kill(-pgid)` требует `libc`. Если посторонний helper оставит потомка с открытым stdout,
  хост вернёт `invalid_report` через ограниченное время (`READER_GRACE`), а не зависнет.
  Завершение дерева — EV-1.1b. Проверяемый probe есть (`probe::StartupFacts`): helper
  сообщает cwd, окружение, pgid и открытые fd, а `Host::require_hardened_startup()` сверяет
  их с политикой. По умолчанию проверка выключена, потому что закрыть унаследованные
  дескрипторы безопасно нельзя (нет libc без `unsafe`, а `unsafe_code = "forbid"`).
- **Коммита эффектов, RNG, replay, Safe Mode, интеграции в приложение/сессию** — это
  EV-1.3/1.4/1.5 и последующие срезы. SDK v0 (ADR-0067) уже исполняется: guest видит
  замороженный `ctx.view`, читает committed-строки своего namespace, stage'ит
  `store`/`journal`/`cache`, а `HostOutcome.effects` несёт проверенный батч. Ничего из этого
  не коммитится и не активирует плагин в кампании; `ctx.dice`/`ctx.rng` отказывают
  `rng_unavailable`.
- **Windows/macOS** — fail-closed `unsupported_platform`, без fallback в поток.
- **Общего ограничения RSS** — logical effect budgets и bounded
  JSON bytes не измеряют allocator overhead, VM-side flattening и все копии snapshot.
  Standalone Overlay вне SDK нового Counter не получает.

LRU кэша (`t-c01fce52`, ADR-0066) отделён от TTL: map содержит значения и expires_at,
очередь — уникальные ключи LRU→MRU. Get-hit/set обновляют MRU, miss не меняет порядок;
get не продлевает TTL. Одинаковый SDK now не создаёт ties. Touch O(capacity), память
очереди O(capacity); API и policy budgets прежние, cache_writes остаются в call order.

Отчёт helper и запрос имеют версию 3; helper проверяет request version до state/Runtime.
Wire изменения store различают
`{op:"set",key,value:null}` и `{op:"delete",key}`; Rust API `Option<Value>` сохранён.
Отчёты версии 2 отклоняются: их null двусмыслен. Хост проверяет квоты полного конечного
namespace, а не промежуточных шагов сортированного отчёта. Guest соблюдает квоты после
каждой операции; локальный отказ Prelude записывается в Rust до throw и уничтожает batch.
По [ADR-0068](../../docs/adr/0068-sdk-effect-budgets.md) обязательные effect_count/bytes
ограничивают каждый mutator, включая overwrite/delete absent, до накопления; default
candidate — 4096 / 1 MiB. effects_limit сохраняет первый poison; get cap/ошибка UTF8
тоже откатывают batch. Host проверяет бюджет конечного batch, историю overwritten calls
считает helper. Report кодируется capped writer до stdout, overflow даёт пустой OutputLimit.

## Пример

```rust
use dnd_plugin_host::host::SdkInput;
use dnd_plugin_host::{
    AllowedSource, CancelHandle, HelperLocation, Host, HostPolicy, InvokeRequest,
};

let host = Host::new(HostPolicy::v0(), HelperLocation::BesideParent)?;
let source = AllowedSource::internal_fixture("fixture.healthy", "'ok'", 1);
let outcome = host.invoke(InvokeRequest {
    campaign: "campaign-a",
    attempt: 1,
    source: &source,
    input: "{}",
    sdk: SdkInput::default(),
    cancel: CancelHandle::new(),
})?;
assert_eq!(outcome.value.as_deref(), Some("ok"));
# Ok::<(), dnd_plugin_host::HostError>(())
```

`HostPolicy::v0()` — кандидаты для внутренних фикстур, не SLA и не релизный профиль.

## Проверки

```bash
cargo test -p dnd-plugin-host        # включая SDK, codec и прямые кадры реального helper
cargo clippy -p dnd-plugin-host --all-targets -- -D warnings
```

Покрыто: бесконечный цикл, рекурсия, исчерпание памяти, превышение результата, отклонение
`Date`/`Math.random`, свежий realm, битый/чужой кадр, helper без отчёта, отсутствующий helper,
cancel, supervision deadline, потомок с открытым pipe, большой запрос к helper, который не
читает stdin, flood в stderr, backpressure, cooldown с изоляцией кампаний, невалидная
политика, ограничение входа, fencing generation/attempt/hash. Для SDK: staged-запись без
коммита, чтение своего namespace, откат всего батча после отказа (в том числе пойманного),
лимиты значения и журнала, `rng_unavailable`, замороженный `view`, недоступный мост `__sdk`,
детерминизм батча, отказ при батче больше бюджета отчёта, повторная валидация хостом
(чужой namespace, квота по результирующему состоянию).
Регрессии review дополнительно проверяют локальные отказы и подмену intrinsics,
null/delete через кадр, tagged codec и fencing версии 2, перестановки на key/byte квоте,
несортированные/повторные ключи и незаконные значения.
