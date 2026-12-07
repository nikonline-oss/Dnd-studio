# 0075. Приватные store/journal-факты плагина и транзакционная проекция

- Статус: **Предложено; ограниченный data-срез реализован, ручная приёмка отдельно**
- Дата: 2026-12-07
- Решение: `n-b1a9a4a7a363`, агентская рецензия по поручению владельца
- Карточка: `t-11cf2d73`, родитель EV-1.3 `t-98dc2b56`

## Контекст и граница

SDK уже возвращает staged effects, однако CampaignEngine не запускает этот guest.
Начатые protocol/core/DB изменения вводили факты и SQL-таблицу без проверки проекции,
проверяли промежуточные квоты и оставляли пустые namespace после удаления. Это давало
различные хеши памяти и загруженного состояния. Общая player-проекция также клонировала
новое приватное поле без очистки.

Срез заканчивает хранение фактов через существующие trusted internal
`CampaignEngine::commit_events` / `CampaignDb::project`, с прежней транзакцией
журнала, receipt, pending-операции и SQL-проекции. Нового клиентского входа Event[] нет.
`InvokePluginEntrypoint` — типизированное намерение, которое текущие apply/submit/
offline-пути отвергают. Оно не запускает helper и не расходует RNG. Пакеты source3
не становятся установимыми или исполняемыми.

## Факты и повторное использование

`PluginStoreChanged` несёт content SHA-256 и строго отсортированные уникальные
изменения `Set { key, value }` / `Delete { key }`. JSON null остаётся значением.
`PluginJournalRecorded` несёт namespace и записи local kind/payload в порядке вызовов.
Opaque payload не является произвольным системным событием или envelope.

Общие DTO/константы находятся в `dnd_protocol::plugin_store::model`, validation и
batch budget разделены по ответственности. Публичный facade сохраняет пути типов
и функций. Канонический JSON переиспользует `patch::canonical_value`, дополнительного
writer нет. SQL-адаптер `campaign/store/plugin_store.rs` отделён от CRUD установленных
плагинов; normal load и транзакционная проекция используют общую проверку строк.

## Лимиты и итоговое состояние

| Граница                      | Лимит                                                           |
| ---------------------------- | --------------------------------------------------------------- |
| Namespace                    | 64 lowercase hex characters, SHA-256 контента                   |
| Key                          | 128 UTF-8 bytes, до 8 непустых сегментов `[a-z0-9_-]` через `.` |
| Value                        | 64 KiB canonical JSON, nesting depth 8, только JS-safe integers |
| Финальный namespace          | 1024 keys, 1 MiB canonical value bytes                          |
| Changes в EventBatch         | 2048, включая разные store-факты и namespace                    |
| Journal record               | kind до 64 bytes, payload до 16 KiB, depth 8                    |
| Journal records в EventBatch | 256, включая разные факты и namespace                           |
| Logical content EventBatch   | 2 MiB: canonical values/payloads + UTF-8 keys/kinds             |

Journal kind: `[a-z0-9][a-z0-9._-]*`, без `..`. Размеры считаются на валидированных
значениях; ошибки canonical encoding не превращаются в нулевой размер. Depth,
float, unsafe integer, size, key/order и quotas имеют явные коды отказа.
Journal payload использует общий код `journal_payload_invalid`.

Это логические ограничения. Event envelopes, namespace overhead и transport framing
не включены в content budget; общий RSS, latency и hostile input allocation не
объявляются ограниченными этим срезом. SDK store пока допускает более широкие integers;
JS-safe проверка протокола — дополнительный gate, а не утверждение равенства правил SDK.
Будущий adapter обязан обработать этот отказ до авторитетного коммита.

Квоты namespace проверяются один раз на **итоговом** состоянии, а не после каждого
sorted change: вставка `a-new` перед удалением `z-old` допустима, если итог помещается.
Перезапись считается один раз, delete освобождает место. Ошибка не меняет committed rows.

Один `PluginStoreChanged` — законченный overlay. Следующий store-факт того же
EventBatch проверяется against уже обновлённые rows той же транзакции. Несколько
частичных overlays не объединяются и не переупорядочиваются для прохождения квоты;
общий content/count budget EventBatch при этом не сбрасывается между фактами.

## Одна транзакция и replay

Для каждого `BatchRecord.batch` общий budget проверяется до receipt/append. Несколько
BatchRecord в одной записи истории имеют отдельные budgets, но одну SQL-транзакцию.
Перед изменением строк store проверяется against current namespace, прочитанного тем
же transaction connection. Отдельный event projector также проверяет форму факта.
Ошибка откатывает receipt, event_log, pending и предшествующие projection writes.
Память, seq и journal chain движка меняются только после успешного commit.
Неверные сохранённые rows дают `DbError::InvalidData` при load.

Store хранится в `plugin_store` и authoritative GameState/checkpoint; journal —
только в event_log. Пустая namespace всегда отсутствует: после последнего Delete
и delete отсутствующего ключа память совпадает с SQLite load/replay/hash. Namespace
по content hash переживает uninstall/upgrade, новый контент начинает с других rows.

Rebuild использует тот же event projector, очищает и восстанавливает store в своей
транзакции. Budget surviving фактов сбрасывается по **исходному batch_seq**; legacy
row без marker считается отдельным фактом. Void не создаёт новые batch boundaries.
Replay не запускает JS, RNG или текущие правила плагина.

## Приватность и версии

Player/spectator получают Redacted на местах store/journal events с прежними seq/count.
GM/CoGM получают исходные факты через существующий авторитетный путь. `players_state`
явно очищает store; network Snapshot DTO не содержит его ни для одной роли. Полный
checkpoint содержит private rows и не является сетевым snapshot.

Protocol 21 → 22 отражает новые wire variants. State encoding 1 → 2 отражает новое
checkpoint поле. Migration 0031 создаёт таблицу и удаляет несовместимые **derived**
checkpoint rows после штатного pre-migration backup. Их хеши не переписываются и не
объявляются format2. Event_log, receipts, pending и runtime version сохраняются.
Старые кампании открываются через projection, новая кампания получает genesis2
штатным lifecycle; новые checkpoints включают store.

## Проверки и оставшаяся работа

Публичные тесты protocol/core/DB проверяют точные лимиты, final quota swaps,
unique order/null/delete, privacy, restart/hash, same-tx rollback, DB fault,
original batch grouping, migration/backup, rebuild/void и fail-closed invoke.
Generated bindings и schema/wire snapshots обновляются штатными generators;
прежние payload hashes сохраняются.

Typed guest adapter, actor/readset/generation pinning после async, SDK effect
conversion, терминальные отказы/receipts, durable entropy и dice audit — следующие
срезы EV-1.3/1.4b. Execution trust, grants/OS isolation/Safe Mode, IPC/WS/native
приёмка не объявляются готовыми. Родитель EV-1.3 остаётся doing.
