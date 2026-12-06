# 0070 — Durable receipt принятого intent, включая пустой batch (предложено)

Статус: **Предложено**. Срез EV-2.2 по `t-4a750a98`, решение рецензента-агента по
делегированию владельца 2026-12-06 (вариант A с правками).
Миграция — [`0029_intent_receipts.sql`](../../crates/dnd-db/migrations/campaign/0029_intent_receipts.sql),
чтение — [`campaign/event_log.rs`](../../crates/dnd-db/src/campaign/event_log.rs),
запись — [`campaign/projection.rs`](../../crates/dnd-db/src/campaign/projection.rs).

## Контекст

Идемпотентность строится на durable receipt принятого intent (ADR-0015): повтор с тем же
`intent_id` и тем же payload возвращает прежний outcome, с другим payload — отказ. Receipt
читался из `event_log` запросом `GROUP BY intent_id`.

У этого есть дефект, зафиксированный в карточке EV-2.2: батч без событий не пишет ни одной
строки, поэтому принятый no-op не оставляет следа. После рестарта `accepted_intent` ничего не
находит, и повтор исполняется заново. Сейчас core не производит пустых батчей из intent, но
исполняемый плагин (EV-1.3) — производит: «ничего не изменилось» должно быть durable-фактом,
а не отсутствием записи.

## Решение

### 1. Отдельная таблица receipt, один writer

```sql
CREATE TABLE intent_receipt (
    intent_id   TEXT PRIMARY KEY NOT NULL,
    intent_hash TEXT CHECK (intent_hash IS NULL OR length(intent_hash) = 64),
    last_seq    INTEGER NOT NULL CHECK (last_seq >= 0),
    at_ms       INTEGER NOT NULL
) STRICT;
```

Пишется в той же транзакции, что `event_log` и проекция (`project_with_pending`), ровно для
батчей с `caused_by = Some(intent_id)`. Второго commit path нет: единственный `INSERT INTO
event_log` и единственный `INSERT INTO intent_receipt` живут в одной функции.

Батч без intent и без событий (служебный reconnect join) не пишет ни receipt, ни события и
даже не начинает запись — это проверяется тестом, чтобы будущий рефактор не начал плодить
receipt'ы на служебные операции.

### 2. Append-only и без «мягкой» идемпотентности

`intent_receipt` защищён `BEFORE UPDATE`-триггером, как `event_log`. Вставка — обычный
`INSERT`, не `ON CONFLICT`/`OR IGNORE`: второй батч с тем же `intent_id` должен падать, а не
молча сохранять первый исход. Ошибка backfill при переигрывании миграции тоже не должна
скрываться.

### 3. Чтение: receipt первым, `event_log` как фолбэк

`accepted_intent` сначала спрашивает `intent_receipt`, при промахе — прежний
`GROUP BY` по `event_log`. Это read-only фолбэк: он сохраняет корректность для кампаний,
записанных до миграции, и для любого будущего пути, который добавит события без receipt.
Он не становится вторым writer'ом и не возвращает «два источника истины» — источник один,
фолбэк только страхует чтение.

`recent_intents` читает receipt и сортирует по `at_ms`, затем `rowid`. Сортировка по
`last_seq` сломалась бы именно на no-op: пустой батч делит `seq` с предыдущим событием, и
свежие записи произвольно выпадали бы из окна.

### 4. Backfill

Миграция наполняет receipt из строк, где `intent_id` уже записан. `intent_hash` и `at_ms`
берутся из строки с максимальным `seq`, а не `MAX()` по колонкам: `MAX` над TEXT —
лексикографический и игнорирует NULL, а один intent может занимать несколько строк. Строки до
миграции 0004 остаются с `NULL` hash, что ADR-0015 уже трактует как «тот же id — повтор».

### 5. Пустой батч не сжигает seq

`EventBatch::last_seq()` для пустого батча равен `seq - 1`, а `next_seq` не двигается.
Receipt для no-op указывает на событие перед ним; ответ `Accepted { seq }` для повтора тот же,
что и в оригинале. Протокол не менялся: клиент и раньше отбрасывает пустые батчи.

### 6. Граница: patch precondition

`TouchedPatch::check_before` (ADR-0064) в этот срез **не** подключён: producer'ов патчей ещё
нет, а проверка требует текущего объекта в виде JSON-карты, которой в проекции нет.
Атомарность обеспечивает единственная транзакция. Это осознанное изменение объёма карточки
EV-2.2, а не забытая часть: обещание ADR-0064 переносится на отдельный срез вместе с первым
producer'ом, и на доске заведена отдельная карточка.

## Альтернативы

- **Писать no-op как фиктивное событие.** Отклонено: событие — это изменение; «ничего не
  произошло» не должно попадать в журнал и в дельты ADR-0053.
- **Держать receipt в `event_log` с nullable `event`.** Отклонено: ломает инвариант
  `event TEXT NOT NULL` и смешивает журнал с receipt.
- **`INSERT OR REPLACE` / `ON CONFLICT DO UPDATE`.** Отклонено: скрывает повторное исполнение
  и ломает append-only.
- **Сортировать окно по `last_seq`.** Отклонено: no-op делит seq, окно начнёт терять свежие
  записи.
- **Подключить `check_before` сейчас.** Отклонено: нет producer'а и нет JSON-проекции объекта;
  проверка была бы мёртвым кодом.

## Последствия

- Исполняемый no-op (EV-1.3) получает durable outcome без выдуманного события.
- `event_log` остаётся журналом событий; receipt — отдельный факт приёма.
- Инвентарь запросов ADR-0008 вырос со 102 до 104 и обновлён вместе с таблицей тестов.
- Схема кампании изменилась одной таблицей, индексом и триггером; pre-migration backup уже
  включён в lifecycle. Экспорт (VACUUM INTO) копирует файл целиком, перечислений таблиц нет.
- Повторный `intent_id` теперь падает на receipt: один intent — один батч. Тест атомарности
  `pending_projection` обновлён на два разных intent'а; цель теста (откат ранних записей при
  падении позднего батча) сохранена.
- `PROTOCOL_VERSION`, wire-типы, bindings и публичный Rust API не менялись.

## Свидетельства

- [`crates/dnd-db/tests/intent_receipts.rs`](../../crates/dnd-db/tests/intent_receipts.rs) —
  8 сценариев: receipt пустого батча без сдвига seq, durable no-op после reopen, backfill
  legacy через `run_to(28)`, откат receipt при падении вставки, отсутствие receipt у
  служебного батча, порядок окна при равных seq, append-only и отказ второго батча.
- Существующие `engine.rs`, `queries.rs`, `pending_projection.rs`, `local_server.rs`
  (включая `storage_failure_changes_nothing` и `idempotency_survives_reopen`) зелёные.
- Снапшот схемы обновлён: таблица, индекс `intent_receipt_at_ms`, триггер
  `intent_receipt_no_update`.
