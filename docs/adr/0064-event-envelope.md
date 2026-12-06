# 0064 — Event envelope v1 и `touched`-патчи (предложено)

Статус: **Предложено**. Срез EV-2.1 по `n-8616263a7272`, карточка `t-a2313e6a`.
Реализована только спецификация: чистый модуль
[`dnd_protocol::patch`](../../crates/dnd-protocol/src/patch.rs) и fixtures. Действующий
конверт протокола (`v = 20`), `Event`, `EventBatch` и `bindings.ts` не изменены; replay,
snapshots, void, новые события и запись в БД остаются EV-2.2/2.3/2.4.

## Контекст

Источник (`docs/new.md`, §2.1) предлагает самодостаточное событие с полями
`seq`, `type`, `timestamp`, `actorId`, `pluginId`, `pluginVersion` и `touched[]`, где у
каждого затронутого объекта есть `before`/`after` только по изменённым полям плюс
`schemaVersion`. Там же записан инвариант:

> `hash(before) == current_projection_state`

Этот инвариант невыполним и не должен попасть в реализацию. `before` содержит только
изменённые листья, а хэш состояния покрывает объект целиком; сравнение таких величин
даёт ложное расхождение на каждом корректном событии. Критерий карточки прямо
запрещает сравнивать хеш частичного `before` с полным `GameState`.

Текущее устройство, с которым спецификация должна сосуществовать:

- 68 вариантов `Event`, почти все несут полный DTO и применяются идемпотентно без знания
  предыдущего состояния;
- `event_log` уже хранит `seq`, `intent_id`, `intent_hash`, `actor_user_id`, `created_at`,
  `batch_seq` отдельными колонками, а событие — одним JSON-столбцом;
- `PayloadHash` фиксирует канонический вид пары `(expected_version, intent)`.

## Решение

### 1. Конверт

Событие адресуется существующим `seq`; конверт добавляет:

| Поле      | Тип                                                   | Правило                                               |
| --------- | ----------------------------------------------------- | ----------------------------------------------------- |
| `format`  | `u8`                                                  | Версия этой схемы, сейчас `1`                         |
| `seq`     | `seq` протокола                                       | Присваивается хранилищем, не отправителем             |
| `actor`   | пользователь + роль                                   | Из аутентифицированного контекста, не из payload      |
| `time`    | миллисекунды                                          | Штамп принимающей стороны, детерминированный в тестах |
| `plugin`  | `{id, version, apiVersion, packageSha256}` или `null` | Только для событий, произведённых правилами пакета    |
| `touched` | непустой список патчей                                | Один объект — один патч, без дублей                   |

`actor` и `plugin` — происхождение, а не полномочие: подпись пакета не делает его payload
авторитетным, и клиент не задаёт себе ни actor, ни pluginId.

### 2. Патч

```
{ object, id, schemaVersion, kind, before, after }
```

`kind` — `created | updated | moved | deleted | scalar`; `before` и `after` — словари
`путь → JSON-значение`. Путь — до 8 сегментов `[A-Za-z0-9_-]`, разделённых точкой.

Правила формы (проверяются `TouchedPatch::validate`):

- `created`: `before` пуст, `after` непуст;
- `updated`: оба непусты и называют один и тот же набор путей;
- `moved`: ровно `x` и `y` — last-write-wins координаты без смены версии;
- `deleted`: `before` непуст, `after` пуст;
- `scalar`: ровно один путь (например, игровые часы);
- больше 4096 полей, пустой набор или дубль `(object, id)` в конверте — отказ.

### 3. Канонический вид и проверка `before`

Канонический вид — то, что хэшируется и сравнивается:

- ключи объектов сортируются по байтам UTF-8 на каждом уровне, разделители без пробелов;
- только целые числа в диапазоне JavaScript `±(2^53 − 1)`; float — отказ;
- массивы сохраняют порядок, дубликаты значимы;
- `null` — явное значение; отсутствующий путь в патч не входит и не хэшируется;
- вложенные объекты кодируются целиком, если они попали в значение листа.

Проверка вместо невыполнимого инварианта:

```
expected = canonical(before)
actual   = canonical(project(fields(before), current_object))
expected == actual  → Match
иначе               → Diverged { expected_sha256, actual_sha256 }
```

`project` снимает с текущего объекта **те же пути**; несовпадение любого листа — расхождение.
Полное состояние в сравнение не попадает никогда. Хэш экспортируется как
`PatchHash` (та же hex-кодировка, что у `PayloadHash`).

`Diverged` — это `state_diverged`: batch не пишется частично, событие не эмитится.
Контракт реакции зафиксирован здесь, реализация в EV-2.2.

### 4. Удаление — вид, а не маркер

`docs/new.md` предлагает помечать удаление через `after = null` и флаг `deleted`. Это
противоречит правилу «null — явное значение»: тогда `null` нельзя отличить от «поле
стало null». Поэтому удаление выражается `kind: "deleted"`, а `null` остаётся значением.
Уточнение зафиксировано здесь, чтобы обе семантики не существовали одновременно.

### 5. Пространства имён и новые имена событий

| Namespace    | Что входит                                                                 | Журнал UI     |
| ------------ | -------------------------------------------------------------------------- | ------------- |
| `core`       | сущности кампании: персонажи, токены, карты, предметы, бой, доски, зоны    | нет           |
| `rules`      | правила системы: `plugin_runtime`, запросы бросков, срабатывания триггеров | нет           |
| `ui_journal` | записи журнала, чат, библиотека, воспроизведение звука                     | да, как текст |
| `diagnostic` | `RulesViewUpdated`, `Redacted`                                             | нет           |

Зарезервированные имена (объявлены здесь, **не эмитятся** в EV-2.1):

- `dice.roll` — типизированный факт аудита броска, не строка журнала;
- `trap.save.rolled` — факт спасброска конкретной цели, связанный с триггером;
- `damage.applied` — типизированный факт урона/временных хитов.

UI-журнал и типизированные факты ядра — разные каналы: запись журнала не становится
авторитетным event без проверки namespace, размера, доступа и схемы. Эмиссию определяют
EV-1.3/1.4.

### 6. Видимость

`before` и `after` проходят ту же политику получателя, что snapshot (ADR-0049).
`retain_visible` получает **полный** путь поля, а не корневой сегмент: политика листов
вложенного `sheet_json` иначе протекала бы под видимым корнем. После фильтрации патч
проверяется снова; частичный `moved` (скрыта одна координата) отбрасывается целиком, а
патч без видимых полей не попадает в конверт вовсе. Скрытое поле не попадает игроку ни
в `before`, ни в `after`, ни в производные представления; `Redacted` сохраняет номер `seq`, чтобы нумерация
оставалась непрерывной. Это ограничение канала, а не доказательство отсутствия скрытых
каналов у привилегированного кода.

### 7. Проекция листа

`CharacterDto.sheet_json` — JSON-**строка**, а не объект. Поэтому листовые пути вида
`sheet_json.hp` нельзя снять с сетевого DTO напрямую: получатель обязан сначала разобрать
лист в объект и только потом применять `check_before`. Ограничение закреплено тестом
`the_wire_dto_needs_a_parsed_sheet_before_leaf_paths_work`; EV-2.2 реализует проекцию
поверх разобранного листа, а не поверх провода.

### 8. Совместимость

- 68 существующих событий и их JSON не меняются; журнал не переписывается.
- Новый конверт аддитивен: старый клиент продолжает получать `EventBatch` с полными DTO.
- `schemaVersion` относится к объекту, а не к пакету; версии пакета/API — отдельные поля
  (`pluginVersion`, `apiVersion`) и отдельная задача EV-1.5.

## Соответствие существующих событий

Форма: `full` — остаётся полным DTO (поток фактов, не правка полей), `patch` — выразимо
патчем, `non_patchable` — патчем не выражается по смыслу.

| Вариант                                              | Объект        | Форма            | Namespace  | Примечание                                |
| ---------------------------------------------------- | ------------- | ---------------- | ---------- | ----------------------------------------- |
| `RulesViewUpdated`                                   | RulesView     | non_patchable    | diagnostic | производное представление                 |
| `ItemCreated/Updated/Deleted`                        | Item          | patch            | core       | `ItemDeleted` — `deleted`                 |
| `GameTimeAdvanced`                                   | GameClock     | patch (`scalar`) | core       | мета, не сущность                         |
| `PluginRuntimeUpdated`                               | PluginRuntime | non_patchable    | rules      | внутреннее состояние движка               |
| `CampaignMetaUpdated`                                | CampaignMeta  | patch            | core       |                                           |
| `MapCreated/Updated/Deleted`                         | Map           | patch            | core       |                                           |
| `FogApplied` / `FogReset`                            | Map.fog       | non_patchable    | core       | операция добавления/сброса                |
| `TokenCreated/Updated/Deleted`                       | Token         | patch            | core       |                                           |
| `TokenMoved`                                         | Token.x/y     | patch (`moved`)  | core       | last-write-wins                           |
| `CharacterCreated/Updated/Deleted`                   | Character     | patch            | core       | `sheet_json` — только по листьям          |
| `JournalEntryCreated/Updated/Deleted`                | JournalEntry  | patch            | ui_journal | текст целиком                             |
| `JournalFolderCreated/Updated/Deleted`               | JournalFolder | patch            | ui_journal |                                           |
| `AssetRegistered`                                    | Asset         | full             | core       | метаданные бинарника                      |
| `AssetUpdated`                                       | Asset         | patch            | core       | папка/имя                                 |
| `CombatStarted/Updated/Ended`                        | Combat        | patch            | core       |                                           |
| `CombatantAdded/Updated/Removed`                     | Combatant     | patch            | core       |                                           |
| `ChatMessagePosted`                                  | ChatMessage   | full             | ui_journal | только добавление                         |
| `UserJoined`                                         | User          | full             | core       | создаёт сервер, intent'а нет              |
| `PluginInstalled/Uninstalled`                        | Plugin        | full             | rules      | идентичность установки                    |
| `SystemPluginSet`                                    | —             | patch (`scalar`) | rules      | `id`                                      |
| `BoardCreated/Updated/Deleted`                       | Board         | patch            | core       |                                           |
| `BoardNodeCreated/Updated/Deleted`, `BoardNodeMoved` | BoardNode     | patch            | core       | `moved` для координат                     |
| `BoardEdgeCreated/Updated/Deleted`                   | BoardEdge     | patch            | core       |                                           |
| `ZoneCreated/Updated/Deleted`                        | Zone          | patch            | core       |                                           |
| `TriggerCreated/Updated/Deleted`                     | Trigger       | patch            | rules      |                                           |
| `TriggerFired`                                       | TriggerFired  | full             | rules      | факт, не правка сущности                  |
| `TokenEffectApplied/Updated/Removed`                 | TokenEffect   | patch            | core       |                                           |
| `RollRequested/Updated`                              | RollRequest   | patch            | rules      |                                           |
| `LibraryFolderCreated/Updated/Deleted`               | LibraryFolder | patch            | ui_journal |                                           |
| `SoundPlayed`/`SoundStopped`                         | —             | full             | ui_journal | широковещательное воспроизведение         |
| `PlaylistCreated/Updated/Deleted`                    | Playlist      | patch            | ui_journal |                                           |
| `EventVoided`                                        | —             | non_patchable    | gm_only    | ADR-0073; диапазон отменённого батча      |
| `SceneEnded`                                         | —             | non_patchable    | all        | ADR-0065/0073; единственное событие батча |
| `Redacted`                                           | —             | non_patchable    | diagnostic | не хранится, сохраняет `seq`              |

## Альтернативы

- **Оставить `hash(before) == state_hash`** — отклонено: инвариант ложен по построению и
  давал бы расхождение на каждом корректном событии.
- **Сравнивать `before` с полным объектом по подмножеству ключей** — отклонено: требует
  доверия к форме объекта на стороне получателя и смешивает представление с доменом.
- **Кодировать удаление `null`-маркером** — отклонено: лишает `null` собственного значения.
- **Ввести конверт в действующий протокол сразу** — отклонено: критерий карточки требует
  спецификации и совместимости до кода; протокол, bindings и БД не меняются в этом срезе.
- **Пусть `touched` заполняет плагин** — отклонено: произвольный payload плагина не
  становится авторитетным Event без namespace, размера, доступа и схемы.

## Последствия

- EV-2.2 использует `TouchedPatch`/`TouchedEnvelope` как вход проекции и `check_before`
  как предкоммитную проверку; `state_diverged` — стабильный код отказа.
- EV-2.3 (snapshots) хэширует состояние этой же канонической функцией.
- EV-2.4 (void) опирается на `seq`-адресацию и не меняет патчи.
- Клиентский `bindings.ts` не меняется: `patch` не экспортируется через specta, пока
  протокол не начнёт передавать конверт (EV-2.2).

## Свидетельства

- `crates/dnd-protocol/src/patch.rs` — каноническое кодирование, `PatchHash`,
  `check_before`, `retain_visible`, `parse_canonical`.
- `crates/dnd-protocol/tests/patch.rs` — 17 публичных сценариев.
- `crates/dnd-protocol/tests/fixtures/envelope/` — легаси-событие, его патч, удаление,
  перемещение, скрытое поле и расхождение.

## Дополнение 2026-12-06 (EV-2.2)

Фраза «EV-2.2 использует `check_before`» уточняется: срез EV-2.2 подключил durable receipt
принятого intent (ADR-0070) и сохранил атомарность единственной транзакции, но `check_before`
в него не вошёл. Причина: у конверта пока нет producer'а, а проверка требует текущего объекта
в виде JSON-карты, которой проекция не хранит. Подключение `check_before` к атомарной проекции
идёт отдельным срезом вместе с первым producer'ом патчей; на доске заведена отдельная карточка.
`dnd_protocol::patch` остаётся спецификацией и не изменён.
