# Prelude SDK v0

Контракт исполняемого модуля плагина: что guest видит и что он может попросить у хоста.
Решение и границы — [ADR-0067](adr/0067-prelude-sdk.md); авторам типы нужны из
[`crates/dnd-plugin-host/sdk/prelude.d.ts`](../crates/dnd-plugin-host/sdk/prelude.d.ts).
Runtime — [`profile.rs`](../crates/dnd-plugin-host/src/profile.rs) (устанавливает `ctx`) и
[`sdk.rs`](../crates/dnd-plugin-host/src/sdk.rs) (операции и их проверка).

Статус: v0 в срезе EV-1.2. Эффекты не коммитятся: хост возвращает проверенный batch,
применение к кампании — EV-1.3. RNG и dice отсутствуют до EV-1.4.

## Что получает guest

Одно выражение в свежем realm, без FS, сети, таймеров, `Date.now` и `Math.random`
(`DeterminismViolationError`). Модуль обязан вернуть строку; иное — guest exception, хост
значения не приводит.

| Что                   | Гарантия                                                                                                                            |
| --------------------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| `ctx.view`            | `JSON`-снимок, который передал вызывающий, глубоко заморожен. Хост его **не** фильтрует: состав ограничивает вызывающий по ADR-0049 |
| `ctx.plugin`          | `contentSha256`, `generation`, `sdkVersion` — выставляет хост, guest их не задаёт                                                   |
| `ctx.store`           | committed-строки namespace'а своего контент-хэша + staged-запись в памяти вызова                                                    |
| `ctx.cache`           | производные подсказки с TTL/LRU в памяти вызова                                                                                     |
| `ctx.journal`         | staged-записи с namespace хоста, локальной меткой и payload                                                                         |
| `ctx.dice`, `ctx.rng` | всегда `rng_unavailable`                                                                                                            |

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
| `journal.record(type, payload)` | —              | свой namespace, staged           | guest, при коммите — по checks EV-1.3 | `journal_type_invalid`, `journal_payload_invalid`                                           |
| `dice.roll(expr)`               | —              | —                                | guest                                 | `rng_unavailable`                                                                           |
| `rng.next()`                    | —              | —                                | guest                                 | `rng_unavailable`                                                                           |

Значения ключей — `[a-z0-9_-]` сегментами через точку, до 128 байт и 8 сегментов; значение —
канонический JSON до 64 KiB, глубина до 8; на namespace до 1024 ключей и 1 MiB. Метка журнала —
`[a-z0-9][a-z0-9._-]*`, до 64 байт; payload до 16 KiB канонического JSON. Кэш ограничен
`cache_entries` и `cache_ttl_ms` из политики хоста.

## Правила батча

1. **Read-your-writes.** `get` видит то, что `set` записал ранее в этом же вызове; `delete`
   сразу читается как `undefined`.
2. **Без коммита.** Ничего не пишется: `HostOutcome.effects` — предложение, проверенное хостом.
3. **Весь батч или ничего.** Первый отказ попадает в `SdkState` и обнуляет батч. Последующие
   операции тоже отказывают, а `try/catch` в guest этого не отменяет: отчёт приходит с
   `outcome = sdk_error`, `detail = <код первого отказа>` и пустыми эффектами.
4. **Детерминизм.** `store_changes` идут в порядке ключей, записи журнала и кэша — в порядке
   вызовов; два запуска одинакового bundle дают одинаковый batch.
5. **Отчёт — не событие.** У записи журнала нет полей `seq`, `actorId`, `pluginId`; namespace
   ставит хост из invocation. Guest может положить эти имена только внутрь `payload`.

## Чего здесь нет

- Коммита staged-эффектов в кампанию, авторитетной транзакции и аудита (EV-1.3).
- RNG, бросков и записи `dice.roll` в журнал (EV-1.4); подделывать их локальным генератором
  нельзя — replay не смог бы их повторить.
- Фильтрации `view` по ролям и получателям: её выполняет вызывающий. Типизированный payload и
  санитизация не заменяют noninterference.
- `ctx.creatures.*`, HP/AC/`applyDamage`: это facade системного плагина поверх SDK
  (ADR-0005), а не операция ядра.
- Доступа к сети, файлам, таймерам, `import` и любым другим host-функциям кроме списка выше.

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
