# Prelude SDK v0

Контракт исполняемого модуля плагина: что guest видит и что он может попросить у хоста.
Решение и границы — [ADR-0067](adr/0067-prelude-sdk.md); авторам типы нужны из
[`crates/dnd-plugin-host/sdk/prelude.d.ts`](../crates/dnd-plugin-host/sdk/prelude.d.ts).
Runtime — [`profile.rs`](../crates/dnd-plugin-host/src/profile.rs) (устанавливает `ctx`) и
[`sdk.rs`](../crates/dnd-plugin-host/src/sdk.rs) (операции и их проверка).
Фасад SDK переэкспортирует типы из `sdk/effects.rs`, состояние из `sdk/state.rs` и общие
валидаторы из `sdk/validation.rs`.

Статус: v1 (EV-1.4a, ADR-0074). Эффекты не коммитятся: хост возвращает проверенный batch,
применение к кампании — EV-1.3. `ctx.dice.roll` работает от энтропии, которую передал
вызывающий; `ctx.rng.next` всегда отказывает.
Бюджеты накопления и транспорт описаны в [ADR-0068](adr/0068-sdk-effect-budgets.md).

## Что получает guest

Одно выражение в свежем realm, без FS, сети, таймеров, `Date.now` и `Math.random`
(`DeterminismViolationError`). Модуль обязан вернуть строку; иное — guest exception, хост
значения не приводит.

| Что           | Гарантия                                                                                                                            |
| ------------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| `ctx.view`    | `JSON`-снимок, который передал вызывающий, глубоко заморожен. Хост его **не** фильтрует: состав ограничивает вызывающий по ADR-0049 |
| `ctx.plugin`  | `contentSha256`, `generation`, `sdkVersion` — выставляет хост, guest их не задаёт                                                   |
| `ctx.store`   | committed-строки namespace'а своего контент-хэша + staged-запись в памяти вызова                                                    |
| `ctx.cache`   | производные подсказки в памяти вызова; TTL по переданному времени, LRU по порядку обращений                                         |
| `ctx.journal` | staged-записи с namespace хоста, локальной меткой и payload                                                                         |
| `ctx.dice`    | бросок из pad'а вызова; без pad'а — `rng_unavailable`; хост пересчитывает результат                                                 |
| `ctx.rng`     | всегда `rng_unavailable`: сырой `u64` не является игровым фактом                                                                    |

## Операции

Одинаковая семантика проверки для guest-вызова и для приёма отчёта: обе стороны используют
`store.rs` и `sdk.rs`, поэтому отказ не может быть «почти» принят.

| Операция                        | Read scope     | Effect scope                     | Audience вывода                       | Лимиты и коды отказа                                                                        |
| ------------------------------- | -------------- | -------------------------------- | ------------------------------------- | ------------------------------------------------------------------------------------------- |
| `store.get(key)`                | свой namespace | —                                | guest                                 | `key_invalid`                                                                               |
| `store.set(key, value)`         | —              | свой namespace, staged           | guest                                 | `key_invalid`, `value_too_large`, `value_too_deep`, `not_json`, `quota_keys`, `quota_bytes` |
| `store.delete(key)`             | —              | свой namespace, staged tombstone | guest                                 | `key_invalid`                                                                               |
| `cache.get(key)`                | свои hints     | —                                | guest                                 | `key_invalid`                                                                               |
| `cache.set(key, value)`         | —              | свои hints, производное          | guest                                 | `key_invalid`, `value_too_large`, `value_too_deep`, `not_json`                              |
| `journal.record(type, payload)` | —              | свой namespace, staged           | guest, при коммите — по checks EV-1.3 | `journal_type_invalid`, `journal_payload_invalid`, `not_json`                               |
| `dice.roll(expr)`               | —              | staged draw                      | guest                                 | `rng_unavailable`, `dice_expression_invalid`, `dice_mismatch`                               |
| `rng.next()`                    | —              | —                                | guest                                 | `rng_unavailable`                                                                           |

Значения ключей — `[a-z0-9_-]` сегментами через точку, до 128 байт и 8 сегментов; значение —
канонический JSON до 64 KiB, глубина до 8; на namespace до 1024 ключей и 1 MiB. Метка журнала —
`[a-z0-9][a-z0-9._-]*`, до 64 байт; payload до 16 KiB канонического JSON. Кэш ограничен
`cache_entries` и `cache_ttl_ms` из политики хоста.

Recency кэша не зависит от одинакового SDK timestamp: успешный get и каждый set
перемещают ключ в MRU, miss не переставляет остальные. Overwrite обновляет TTL,
get его не продлевает; на точной границе expiry запись исчезает при чтении. Очередь
LRU→MRU и значения находятся в отдельном `store/cache.rs`, прежний Rust API сохранён.
Ленивое удаление expired записей, capacity0→1 и ttl0→немедленное истечение не меняются.

`effect_count` и `effect_bytes` — отдельные обязательные положительные бюджеты всех
изменяющих вызовов SDK (candidate v0: 4096 / 1 MiB). Каждый set/delete/record расходует
один вызов и JSON bytes своего effect object, включая ключ/op/namespace. Повторные
записи и delete отсутствующего ключа не возвращают квоту; reads её не расходуют.
Array/report overhead ограничивает отдельный `result_bytes`. Превышение даёт
`sdk_error` с `effects_limit` и пустым batch. Проверка remaining count/raw bytes до
parse может опередить per-value отказ для входа за новым cap. В пределах бюджета
прежние коды сохраняются. Ответ get имеет cap 64 KiB + 256 байт конверта; превышение
даёт value_too_large с тем же whole-batch rollback.

## Правила батча

1. **Read-your-writes.** `get` видит то, что `set` записал ранее в этом же вызове; `delete`
   сразу читается как `undefined`.
2. **Без коммита.** Ничего не пишется: `HostOutcome.effects` — предложение, проверенное хостом.
3. **Весь батч или ничего.** Первый отказ попадает в `SdkState` и обнуляет батч. Последующие
   операции тоже отказывают, а `try/catch` в guest этого не отменяет: отчёт приходит с
   `outcome = sdk_error`, `detail = <код первого отказа>` и пустыми эффектами.
   Это включает локальные ошибки типа ключа/метки и сериализации (undefined, функции,
   symbol, BigInt, NaN/Infinity, цикл, бросающий getter/toJSON). Успешные
   преобразования `JSON.stringify` остаются прежними. Бюджетный отказ interrupt/memory/stack
   имеет приоритет над SDKError.
4. **Детерминизм.** `store_changes` идут в порядке ключей, записи журнала и кэша — в порядке
   вызовов; два запуска одинакового bundle дают одинаковый batch.
5. **Бросок нельзя подделать.** Числа берутся из pad'а, который вызывающий вывел из секрета
   хоста и идентичности вызова; хост пересчитывает каждый бросок теми же функциями `dnd-dice` и
   сравнивает результат целиком — грани, модификатор и итог. Подмена с тем же итогом не проходит.
   Повтор того же attempt с другим pad'ом отвергается (`dice_entropy_reused`): иначе guest мог бы
   выбросить неудачный бросок и получить новый. `ctx.rng.next` остаётся отказом.
6. **Отчёт — не событие.** У записи журнала нет полей `seq`, `actorId`, `pluginId`; namespace
   ставит хост из invocation. Guest может положить эти имена только внутрь `payload`.
7. **Null — значение.** `set(key, null)` читается как null и передаётся как запись;
   `delete(key)` создаёт tombstone. В отчёте helper версии 3 это соответственно
   `{op:"set",key,value:null}` и `{op:"delete",key}`. Версия запроса — 3;
   отчёты версии 2 отклоняются без попытки угадать значение прежнего null.
8. **Квоты batch.** Хост проверяет строго отсортированные уникальные ключи и каждое значение,
   затем квоты полного конечного namespace. Порядок отчёта не воспроизводит порядок guest:
   delete перед set или уменьшение перед ростом могут освободить место. Guest всё равно
   обязан соблюдать квоты после каждого своего set. Несортированный/повторный ключ в
   отчёте — `invalid_effects` с причиной `noncanonical_changes`.

## Чего здесь нет

- Коммита staged-эффектов в кампанию, авторитетной транзакции и аудита (EV-1.3).
- Аудита бросков в кампании и записи `dice.roll` в журнал: это EV-1.4b вместе с EV-1.3, где
  появляется авторитетная транзакция. Здесь бросок проверяем, но ещё не сохраняется.
- `ctx.rng.next`: сырой `u64` не является игровым фактом, и отдавать его — значит позволить
  плагину построить генератор, который хост не сможет проверить.
- Фильтрации `view` по ролям и получателям: её выполняет вызывающий. Типизированный payload и
  санитизация не заменяют noninterference.
- `ctx.creatures.*`, HP/AC/`applyDamage`: это facade системного плагина поверх SDK
  (ADR-0005), а не операция ядра.
- Доступа к сети, файлам, таймерам, `import` и любым другим host-функциям кроме списка выше.
- Гарантии общего RSS: Counter ограничивает SDK-produced effects, bounded encoder —
  JSON bytes. Allocator overhead, VM-side stringify/ToCString flattening и все копии
  snapshot этим не измеряются; standalone Overlay вне SDK Counter не ограничивает.
  Исправление LRU (`t-c01fce52`) этих границ не меняет. Исполняются только внутренние фикстуры.

## Как проверить

```bash
cargo test -p dnd-plugin-host            # в том числе tests/sdk.rs
cargo clippy -p dnd-plugin-host --all-targets -- -D warnings
```

`tests/sdk.rs` проверяет через реальный helper: staged-запись и отсутствие коммита, чтение
своего namespace, откат всего батча после отказа (в том числе пойманного), лимиты значения и
журнала, `rng_unavailable`, замороженный `view`, недоступность моста `__sdk`, детерминизм
батча, приоритет бюджетного отказа над `sdk_error` и отказ, когда батч не помещается в
бюджет отчёта.
`tests/sdk/regressions.rs` добавляет пойманные локальные отказы, подмену глобальных
intrinsics, приоритет бюджетов, null/delete после кадра, строгий codec и старую версию
отчёта, законные перестановки на границе key/byte квот и незаконные batch.
`tests/sdk/limits.rs`, `tests/encoding.rs` и `tests/helper_frames.rs` проверяют
накопление до append/parse, ошибку UTF-8 до dispatch, bounded get/result/report и
request3 admission. Отчёт кодируется целиком до stdout; переполнение даёт пустой
OutputLimit, слишком маленький fallback budget — helper error без partial frame.

## Authoritative facts: EV-1.3a

[ADR-0075](adr/0075-plugin-store-facts.md) добавляет protocol/core/DB store/journal
facts и проверку их транзакционной проекции. Guest effects пока не передаются туда
автоматически: typed adapter и применение SDK batch к кампании остаются EV-1.3.
Provisional InvokePluginEntrypoint отвергается всеми текущими submit/offline путями.

Новый wire validator переиспользует canonical JSON протокола и дополнительно
требует JS-safe integers. SDK store допускает более широкие JSON integers, поэтому
равенство контрактов не заявляется. Будущий adapter обязан учесть этот stricter gate,
общий logical batch budget и приватность opaque records. SDK/helper frame versions
и staged store/cache API этим data-срезом не меняются; durable dice audit ещё EV-1.4b.
