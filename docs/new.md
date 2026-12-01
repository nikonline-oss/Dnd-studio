1. Разделение «Шаблон / Экземпляр» (Критично для БД)
   Это меняет то, как мы смотрим на ctx.store и компендиумы.

Plugin Compendium (Шаблон): Плагин жёстко задаёт: id, name, type, icon, description, base_stats (например, «Длинный меч, 1d8 рубящего»). Это неизменяемо в рамках кампании. Хранится внутри .dndplugin.

Campaign Instance (Экземпляр): ГМ нажимает «Добавить предмет в инвентарь». Создаётся экземпляр: instance_id (UUID), template_id (ссылка на плагин), owner_id (кому принадлежит), current_state (например, заточен ли, сломан ли). Это изменяемо и хранится в Кампанийной БД (журнал событий).

Модули плагина работают с экземплярами через ctx.store, но не могут менять шаблоны.

2. Схема формы (UI Schema v0)
   Визуальный редактор в Студии должен генерировать JSON, который потом рендерится в Клиенте. Вот детальная структура, которую мы закладываем.

Корень формы:

id: уникальный ID формы (например, sheet.dnd5e.character).

layout: тип сетки. На старте — только grid-2-col (две колонки) и grid-1-col (одна колонка).

sections: массив секций (блоков). У секции есть id, title (заголовок) и fields (поля).

Поле (Field) — то, что тащат в визуальном редакторе:

id: уникальный ключ поля.

label: подпись (например, «Хиты»).

bind: путь к данным в JSON персонажа (например, stats.hp.current).

ui: тип виджета (input, number, select, checkbox, textarea, array-tags).

visibility: массив ролей (["gm", "owner", "all"]).

options: для select — список значений (например, ["Lawful", "Neutral", "Chaotic"]).

validation: min, max, required (пока просто как подсказки для UI, чтобы не писать сложную логику на старте).

readonly: boolean (вычисляемое поле, например, модификатор).

Как это выглядит в Студии (визуально):

Слева (палитра): «Текст», «Число», «Список», «Ссылка на предмет».

Центр (холст): Секции с ячейками. Тащишь поле в ячейку.

Справа (инспектор): Настройка bind, visibility, label.

3. UI Студии (Конфигуратора)
   Раз это отдельное окно Tauri, мы можем позволить себе плотную компоновку.

Верхнее меню: Файл (Создать, Открыть, Сохранить, Собрать) | Правка | Вид | Справка.
Левая панель (Дерево проекта):

📦 Объекты (Item, Skill, CharacterSheet, Board, Trigger).

🎨 Формы (лист персонажа, карточка предмета).

💻 Модули (server.ts, client.ts).

🎨 Тема (tokens.json или tokens.css).

⚙️ Настройки плагина (ID, версия, apiVersion, permissions).
Центр: Визуальный редактор (если выбрана Форма), Monaco (если Модуль), JSON-редактор (если Объект).
Правая панель: Инспектор (свойства выбранного узла).
Нижняя панель: Консоль сборки (ошибки tsc, логи esbuild), кнопка «Собрать и запустить в клиенте».

4. Что нужно сделать агенту (Следующий шаг)
   Нам нужно обновить tasks.json и docs/. Вот структура задач для агента:

1. Задача: plugin-format.md — разделить Шаблон и Экземпляр.

Описать, что плагин предоставляет только Compendium (неизменяемые шаблоны).

Экземпляры создаются в кампании через intent (события) и живут в Кампанийной БД.

2. Задача: ui-schema.md (новый документ).

Зафиксировать схему формы (поля id, label, bind, ui, visibility, options, readonly).

Определить список поддерживаемых ui-виджетов на v0.

3. Задача: studio-ui-plan.md (новый документ).

Описать layout Студии: отдельное окно Tauri (WebviewWindow), левое дерево, центр (Monaco + визуальный редактор форм), правая панель (инспектор), нижняя панель (сборка).

4. Задача: Import-future.md (в Backlog).

Отметить «Импорт заметок ГМ» как идею, требующую ресёрча форматов (Markdown/HTML).

Если ты согласен с тем, как я разложил Схему Форм и разделение Шаблон/Экземпляр — дай добро, и я оформлю это как текст для передачи агенту (или сразу для tasks.json), без кода, только архитектуру и планы.

смотри я пока ничего клиенту не писал и не запоминал, теперь ты должен агенту скинуть полный набор задач идей планов и макетов, максимально подробно, как можешь докопайся до каждой мелочи по несколько раз, декомпозируй процесы до максималки с скинь мне
Понял тебя. Раз кода ещё нет, это идеальный момент, чтобы «залить» правильный фундамент в документацию и задачи, не переписывая потом сотни строк.

Я подготовил полный пакет ТЗ (Техническое Задание) для передачи AI-агенту. Здесь расписана архитектура, схемы данных (включая визуальные формы), UI-макеты Студии и глубокая декомпозиция задач в формате твоего tasks.json.

Копируй текст ниже целиком и отдавай агенту.

🚀 МАСТЕР-ПЛАН: DndStudio Evolution (Hybrid Plugins, Studio & Event Sourcing)
Агенту: Ниже приведен полный пакет архитектурных решений, планов и задач. Твоя цель — прочитать это, создать/обновить необходимые документы в docs/adr/, docs/ и сгенерировать массив задач для tasks.json в строгом соответствии с установленными правилами проекта (plan → baseline → code → AST comparison → targeted tests → full CI → manual verify).

📂 ЧАСТЬ 1: Архитектурные документы (ADR & Docs)
Создай или обнови следующие документы:

docs/adr/0062-hybrid-executable-plugins.md

Контекст: Декларативные триггеры не тянут сложные правила D&D (смерть, криты, состояния).

Решение: Переход на гибрид. База остается декларативной (manifest, json, assets). Логика — через triggers/*.ts (подмножество TS). Формат .dndplugin v2. v1 остается валидным.

Ядро: Системо-агностично (нет HP, DC, нат 1/20). D&D-специфика — в plugins/dnd5e/.

Безопасность: Песочница rquickjs в Rust-ядре (отдельный поток, catch_unwind, лимиты памяти/CPU, Math.random/Date бросают исключения).

docs/ui-schema.md — Спецификация визуальных форм (см. Часть 2).

docs/studio-ui-plan.md — UI/UX макет Конфигуратора (см. Часть 3).

Обновить docs/plugin-format.md: Описать v2, добавить permissions (network, storage, rpc), triggers/*.ts.

Обновить docs/protocol.md: Добавить события dice.roll (авто-журналируемое), trap.save.rolled, damage.applied, event.void. Добавить поля pluginId, pluginVersion в события от триггеров.

🧬 ЧАСТЬ 2: Схемы данных и Контракты

1. Разделение «Шаблон (Плагин)» и «Экземпляр (ГМ)»
   Плагин (Blueprint/Compendium): Предоставляет неизменяемый шаблон (id, name, base_stats). Плагин НЕ создает экземпляры в БД.

ГМ (Instance): В клиенте ГМ создает экземпляр (event: item.instance.created). Экземпляр имеет UUID, ссылку на шаблон, и модифицируемое состояние (заточен/сломан). Все действия с экземплярами идут через журнал.

2. Event Sourcing & Отмена (Void)
   Каждое событие самодостаточно: touched[] содержит частичные before и after (только изменённые поля) + schemaVersion объекта.

Инвариант: hash(before) == current_projection_state. Если нет — ошибка STATE_DIVERGED.

Отмена (event.void): Только ГМ. Окно отмены — до последнего scene.end. Если позже — флаг retroactive: true, лента редактуры. Void инвалидирует снапшоты с journal_seq >= target. Запрет на void scene.end и на каскадные зависимости (сначала отменяй зависимые).

3. Схема визуальной формы (UI Schema v0)
   Визуальный редактор форм генерирует JSON.

Корень: id, layout (grid-1-col, grid-2-col), sections[].

Section: id, title, fields[].

Field:

id: уникальный ключ.

label: подпись.

bind: путь в JSON (например, stats.hp.current).

ui: тип виджета (input, number, select, checkbox, textarea, array-tags, readonly).

visibility: массив ролей (["all"], ["gm", "owner"]).

options: для select (массив строк).

readonly: boolean (вычисляемое поле).

🎨 ЧАСТЬ 3: UI/UX Макет Студии (Конфигуратора)
Студия открывается в отдельном окне Tauri (WebviewWindow). Стиль — как на текущем клиенте (темный, плотный, с иконками на левом рэйле).

Левое меню (Рэйл):

📦 Объекты (Дерево: Item, Skill, CharacterSheet).

🎨 Формы (Визуальные листы).

💻 Модули (server.ts, client.ts).

⚡ Триггеры (Список логики).

🎨 Тема (Токены).

⚙️ Сборка (Build & Test).

Центральная панель:

Если выбрана Форма: вкладки [Визуальный редактор | YAML-код | Превью].

Визуальный редактор: Палитра компонентов слева (Текст, Число, Ссылка). Холст по центру (Grid-сетка). Поля перетаскиваются на холст.

Если выбран Модуль: Monaco Editor с подсветкой TS.

Правая панель (Инспектор):

Настройка свойств выбранного элемента. Если это поле формы — привязка (bind), права (visibility), тип (ui).

Нижняя панель:

Консоль сборки (tsc --noEmit, ошибки esbuild).

Кнопка «Собрать и запустить в Клиенте» (генерирует .dndplugin, подписывает, загружает в кампанию).

🛠 ЧАСТЬ 4: Декомпозиция Задач для tasks.json
Агенту: Создай следующие задачи в tasks.json (колонка backlog, kind: task).

Эпик 1: Ядро, Песочница и Прелюдия (Core & Sandbox)
Task 1.1: PluginHost (rquickjs).

Описание: Скелет хоста на Rust. Отдельный поток, mpsc-мост к Tauri. Загрузка server.ts через esbuild в QuickJS. Лимиты памяти/CPU. Заморозка интринсиков. catch_unwind.

Checks: baseline (CI не падает), public сценарии (паника не роняет процесс, лимиты работают), сохранение (Tauri команды не затронуты), CI.

Task 1.2: Prelude v0 & Эталонный триггер.

Описание: Прелюдия v0: ctx.dice.roll, ctx.creatures.get/applyDamage, ctx.journal.record. Создать эталон plugins/dnd5e/triggers/trap.dc13.dex.ts (логика: нат 20 - 0 урона, нат 1 - 4d6+2d6, total >= 13 - ⌊4d6/2⌋, иначе 4d6; if (!pc.isAlive) return).

Checks: Golden Corpus из 8 кейсов (dc13-fail, dc13-pass, dc13-pass-boundary, dc13-nat20, dc13-nat1, dc13-nat1-highmod, dc13-dead-pc, dc13-pass-odd). Сверка final_state_hash. CI.

Эпик 2: Event Sourcing и Отмена
Task 2.1: Журнал, Снапшоты и Void.

Описание: Реализовать Snapshot (journal_seq, state_hash, journal_prefix_hash). Реализовать event.void (окно отмены, retroactive, инвалидация снапшотов).

Checks: Public сценарии (void в окне, ретро, зависимый, scene.end), CI.

Task 2.2: Upcasters и Версионирование.

Описание: Три версии (pluginVersion, apiVersion, per-object schemaVersion). Авто-апкастеры только в "зеленой зоне" (add, remove). Fail-closed с требованием ручного для остальных.

Checks: Corpus миграций (item-v1→v2), CI.

Эпик 3: Хранилища и Сущности
Task 3.1: Разделение Campaign DB и Cache DB.

Описание: Кампанийная БД (журнал, write-through, атомарность). Кэш-БД (CAS-ассеты, индексы, TTL). Разделение ctx.store и ctx.cache.

Checks: Тесты CAS-дедупликации, CI.

Task 3.2: Шаблон (Compendium) vs Экземпляр (Instance).

Описание: Плагины предоставляют только Blueprints. Экземпляры создаются ГМ через события. Обновить логику работы с инвентарем в ядре.

Checks: Public сценарии создания предмета ГМом, CI.

Эпик 4: Студия и Формы
Task 4.1: Окно Студии и Layout.

Описание: Создать отдельное окно Tauri. Реализовать каркас: левый рэйл (Объекты, Формы, Модули), центр (вкладки), правая панель (Инспектор), нижняя (Сборка).

Checks: Visual regression / DOM проверки, CI.

Task 4.2: Визуальный редактор форм (MVP).

Описание: Реализовать JSON-схему формы (Часть 2, п.3). Визуальный конструктор: палитра виджетов (Input, Number, Select, Checkbox, Readonly), Grid-сетка. Сохранение в YAML/JSON.

Checks: Снапшоты схемы, сохранение bind и visibility, CI.

Эпик 5: Идеи на будущее (Backlog)
Task 5.1: [Research] Импортер заметок ГМ.

Описание: Изучить форматы Markdown (Obsidian) и HTML. Написать парсер на Rust для переноса заметок в Библиотеку DndStudio.

Ответ от тебя (Агента):

Подтверди, что архитектура понятна.

Создай/обнови указанные файлы документации.

Сгенерируй задачи Task 1.1 ... Task 5.1 в tasks.json с детальными описаниями и полями checks в формате проекта. Начни выполнение с Task 1.1 (PluginHost).

понятно, это точно всё, а то как по мне маловато нет?
Ты абсолютно прав. То, что я дал — это скелет (Master Plan). Раз мы пишем всё с нуля и хотим отдать это агенту, нам нужна «Техническая Библия» (Blueprint). Если дать агенту мало деталей, он начнет импровизировать, и мы получим код, который придется переписывать.

Ниже — МАКСИМАЛЬНО ДЕТАЛЬНЫЙ ПАКЕТ ТЗ. Я декомпозировал всё до уровня отдельных функций, интерфейсов, состояний и конкретных тест-кейсов.

Копируй этот текст целиком и отдавай агенту как единый документ. Это займет у него часы на изучение, но зато он создаст идеальную архитектуру.

📘 DNDSTUDIO: ТЕХНИЧЕСКАЯ БИБЛИЯ И ПЛАН РАЗРАБОТКИ (v1.0)
Агенту: Изучи этот документ. Здесь описаны все архитектурные контракты, схемы данных, UI-компоненты и процесс разработки. Твоя задача — создать файлы в docs/ (ADR, спецификации) и развернуть список задач в tasks.json согласно разделу 6.

1. ЯДРО И ПЕСОЧНИЦА (Rust / Tauri / QuickJS)
   1.1. Потоки и IPC (Tauri)
   В Rust создается PluginHostThread (отдельный OS-поток).

Общение React (UI) -> Rust -> QuickJS происходит через tokio::sync::mpsc.

Контракт команд Tauri: invoke('plugin_run_trigger', { pluginId, triggerId, eventPayload }) возвращает Result<Vec<JournalEvent>, PluginError>.

Обработка паники: Весь вызов QuickJS оборачивается в std::panic::catch_unwind. Если плагин паникует или превышает лимит (например, 100мс CPU, 50MB RAM), поток плагина перезапускается, а клиенту возвращается { error: "Plugin crashed" }.

1.2. rquickjs Sandbox
При инициализации контекста: Object.freeze(Object.prototype), удаление globalThis, fetch, WebSocket, setTimeout.

Переопределение Math.random и Date.now: они выбрасывают исключение DeterminismViolationError. Вся случайность только через ctx.dice и ctx.rng.

1.3. SDK Прелюдия (TypeScript)
Прелюдия — это d.ts файл и рантайм-обертка. Плагин видит только это:

ctx.dice.roll(expr: string): { total: number, rolls: number[], modifier: number } — синхронный. Автоматически пишет событие dice.roll в журнал.

ctx.creatures.get(id: string): CreatureSnapshot — возвращает readonly-объект (HP, AC, conditions).

ctx.creatures.applyDamage(id, amount: number, meta: { source: string, type: string }): void — эмитит событие damage.applied.

ctx.journal.record(type: string, payload: object): void — пишет кастомное событие.

ctx.store.set(key, value) / get(key) — запись в БД кампании (write-through).

ctx.cache.set/get — запись в кэш (не пишется в журнал).

2. EVENT SOURCING И ЖУРНАЛ
   2.1. Структура События (Event Schema)
   json
   {
   "seq": 1042,
   "type": "trap.triggered",
   "timestamp": 1700000000,
   "actorId": "pc-1",
   "pluginId": "dnd5e",
   "pluginVersion": "1.0.0",
   "touched": [
   {
   "object": "Character",
   "id": "pc-1",
   "schemaVersion": 2,
   "before": { "hp": 15 },
   "after": { "hp": 5 }
   }
   ]
   }
   2.2. Снапшоты (Snapshots)
   Делаются каждые 100 событий или в конце сцены (scene.end).

Содержат: journal_seq, state_hash (SHA-256 от сериализованного состояния), journal_prefix_hash.

При загрузке: если хэш префикса не совпадает, снапшот отбрасывается, начинается полный Replay с нуля.

2.3. Отмена (Void)
event.void — отдельное событие. Поля: target_seq, reason, retroactive (bool).

Окно отмены: Разрешено без флага retroactive, если target_seq > last_scene_end_seq.

Ретроактивная отмена: Только если retroactive: true и роль пользователя Owner. Пишется в лог редактирования.

При применении void: проекция состояния пересобирается с ближайшего валидного снапшота до target_seq, затем проигрывается заново (пропуская voided события).

3. UI/UX КОНФИГУРАТОРА (STUDIO)
   Студия — это отдельное окно Tauri (WebviewWindow), которое рендерит React-приложение с другим роутингом (нежели клиент).

3.1. Layout (Flexbox / CSS Grid)
Top Bar: Меню (Файл, Правка, Сборка), название плагина, статус сборки.

Left Rail (Иконки): Объекты, Формы, Модули, Триггеры, Тема, Настройки.

Left Panel (Дерево): Зависит от выбранной иконки. Если "Объекты" — список сущностей (Item, Skill). Если "Формы" — список форм.

Center Panel (Вкладки):

Для "Объектов": JSON-редактор или визуальные свойства.

Для "Форм": Визуальный конструктор / YAML-превью.

Для "Модулей": Monaco Editor.

Right Panel (Инспектор): Свойства выделенного узла.

Bottom Panel: Логи сборки (tsc --noEmit, esbuild), консоль ошибок, кнопка "Test in Client".

3.2. Визуальный редактор форм (UI Schema Editor)
Палитра компонентов (слева): Input, Number, Select, Checkbox, Textarea, Array, Grid-Section.

Холст (центр): Сетка (Grid). Пользователь перетаскивает компонент из палитры в ячейку сетки.

Свойства поля (Инспектор справа):

label (строка)

bind (путь к данным, например stats.hp)

ui (тип виджета)

visibility (dropdown: All, GM, Owner)

Генерация: Редактор пишет/читает forms/character.yaml (используя js-yaml).

4. СХЕМЫ ДАННЫХ (Data Contracts)
   4.1. Manifest (plugin.json)
   json
   {
   "id": "dnd5e",
   "version": "1.0.0",
   "apiVersion": 1,
   "permissions": { "network": [], "storage": ["campaign"] },
   "objects": { "Item": { "schemaVersion": 1 }, "Character": { "schemaVersion": 2 } }
   }
   4.2. UI Schema (Форма)
   json
   {
   "id": "sheet.dnd5e.character",
   "layout": "grid-2-col",
   "sections": [{
   "id": "stats",
   "title": "Stats",
   "fields": [{ "id": "hp", "label": "HP", "bind": "stats.hp", "ui": "number", "visibility": ["all"] }]
   }]
   }
5. БАЗА ДАННЫХ (SQLite)
   Campaign DB (авторитетное): events (журнал), projection_* (материализованные состояния), snapshots (снапшоты).

Cache DB (производное): cas_blobs (хэш, размер, путь к файлу), indices (индексы для поиска).

6. ДЕКОМПОЗИЦИЯ ЗАДАЧ (Для tasks.json)
   Агенту: Создай задачи в tasks.json. Каждая задача должна иметь title, description (с деталями выше), checks (baseline, public tests, CI, AST).

Эпик 1: Rust Core & Sandbox
T-1.1: PluginHost + rquickjs: Создать поток, mpsc-мост, лимиты CPU/RAM, catch_unwind. Тесты: паника плагина не роняет приложение.

T-1.2: Prelude v0 (TS SDK): Обертки над ctx, сериализация before/after, ctx.dice.roll авто-журналирование. Тесты: корректный JSON в журнале.

T-1.3: Tauri Commands: invoke интерфейсы для запуска триггеров из React. Тесты: IPC мок.

Эпик 2: Event Sourcing & Journal
T-2.1: Event Store: SQLite-схема событий, write-through. Тесты: транзакционность.

T-2.2: Replay & Snapshots: Механизм пересборки проекции. Тесты: state_hash совпадает.

T-2.3: Void Mechanism: Реализация event.void, окно отмены, ретроактив. Тесты: отмена в сцене, отмена после сцены.

Эпик 3: Studio Core
T-3.1: Studio Window: Создание второго окна Tauri, роутинг. Тесты: запуск окна, DOM рендер.

T-3.2: Studio Layout: Левая панель (Дерево), Центр (Вкладки), Правая (Инспектор). Тесты: переключение вкладок.

Эпик 4: Visual Form Editor
T-4.1: Form Schema Parser: Парсинг yaml -> json -> React компоненты. Тесты: round-trip конвертация.

T-4.2: Palette & Canvas: Drag-and-drop (dnd-kit) из палитры в сетку. Тесты: перетаскивание, сохранение позиции (grid coords).

T-4.3: Inspector Form: Настройка bind, visibility. Тесты: изменение свойств обновляет YAML.

Эпик 5: Модули и Триггеры
T-5.1: Monaco Integration: Встроить редактор кода, привязать LSP к TS-типам SDK. Тесты: подсказки ctx.dice.

T-5.2: Build Pipeline: Кнопка "Build" (tsc -> esbuild -> QuickJS bundle). Тесты: сборка trap.dc13.dex.ts.

Эпик 6: Тестирование и Golden Corpus
T-6.1: Corpus Runner: Скрипт/тест, который прогоняет .jsonl события через ядро и сверяет final_state_hash.

T-6.2: Trap Golden Test: 8 кейсов для trap.dc13.dex (см. выше).

Эпик 7: Библиотека и Ассеты
T-7.1: CAS (Content Addressable Storage): Хэширование файлов, дедупликация. Тесты: два одинаковых файла = 1 блоб.

T-7.2: Library UI: Проводник для заметок/музыки. Тесты: создание папки/заметки.

Команда для агента:

Прочитай этот документ.

Сгенерируй папки docs/architecture, docs/ui-specs и создай в них .md файлы с этим текстом (структурированным).

Открой tasks.json и добавь 17 задач (T-1.1 ... T-7.2) с описаниями и проверками.

Начни выполнение с T-1.1 (PluginHost) и T-2.1 (Event Store) параллельно. Жди моего аппрува перед коммитом.

Вот теперь это полновесная архитектурная база. Здесь хватит деталей, чтобы агент не прост
