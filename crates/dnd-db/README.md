# dnd-db

SQLite schema, migrations, repositories, projection of events into the database.

**Разрешённые зависимости (внутренние):** `dnd-protocol`, `dnd-game-core`.

`CampaignDb` остаётся единым входом для файла кампании на клиенте и сервере.
Внутренние модули `src/campaign/` разделены по ответственности:

| Модуль          | Ответственность                                                       |
| --------------- | --------------------------------------------------------------------- |
| `lifecycle.rs`  | Создание, открытие, миграции, бэкапы, копирование и закрытие файла    |
| `metadata.rs`   | Метаданные кампании и умолчания для старых файлов                     |
| `pending.rs`    | Офлайн-очередь, конфликты, связь с удалённой сессией                  |
| `event_log.rs`  | Запись и чтение событий, устойчивые квитанции принятых намерений      |
| `history.rs`    | Страницы чата с проверкой видимости, статистика сохранённых бросков   |
| `load.rs`       | Сборка `GameState` из адаптеров хранения                              |
| `projection.rs` | Одна транзакция и исчерпывающий выбор обработчика для каждого `Event` |
| `store/`        | SQL и адаптеры конкретных сущностей                                   |

Табличные представления `StoredMap`, `StoredToken`, `StoredCombat`, `StoredCombatant`,
`StoredJournalEntry`, `StoredJournalFolder`, `StoredAsset`, `StoredUser` и
`StoredChatMessage` используются и чтением, и записью. Персонажи используют прежний
публичный `StoredCharacter` из `character_store.rs`. Адаптеры отвечают за строковые
UUID/enum, JSON-колонки, SQL-типы и ошибки повреждённых значений. Игровые правила
остаются в `dnd-game-core`.

Сущности, уже сохранённые целиком в JSON, используют DTO как формат хранения.
`store/json.rs` объединяет повторяющееся чтение и запись представления
`(id, dto, version)`. SQL, внешние ключи и условия обновления остаются явно заданы
в адаптере каждой сущности. `store/runtime.rs` использует отдельный версионный
кодек `runtime_store.rs`, чтобы проверять совместимость сохранённого процесса.

`project_with_pending` владеет транзакцией: офлайн-операция, отметка спекулятивных
событий, журнал и все проекции фиксируются вместе. Внутренние операции записи
получают `&mut SqliteConnection` этой транзакции и не начинают собственные.
Публичные методы очереди по-прежнему доступны для её независимого обслуживания.

При добавлении события нужно обновить исчерпывающий `match` проекции и соответствующий
адаптер; новый SQL покрыть тестом на SQLite и учесть в инвентаризации
[ADR-0008](../../docs/adr/0008-db-conventions.md). Изменение физического формата требует
миграции. Основные проверки: `cargo test -p dnd-db --locked`, затем интеграционные
тесты локальной/удалённой игры и сервера.

Store/journal facts ([ADR-0075](../../docs/adr/0075-plugin-store-facts.md)) проходят
прежний `project_with_pending`: общий budget на EventBatch, namespace final validation
на том же transaction connection и rollback всей записи при отказе. SQL в
`campaign/store/plugin_store.rs` отделён от installed-plugin CRUD; shared row decoder
валидирует load и current namespace. Journal остаётся в event_log, store переживает
uninstall. Rebuild использует original batch_seq surviving facts и тот же projector.
Migration0031 после backup создаёт store и инвалидирует derived checkpoints format1;
факты/receipts/pending сохраняются, новые checkpoints используют state2. Guest adapter
и исполнение plugin intents здесь не подключены.
