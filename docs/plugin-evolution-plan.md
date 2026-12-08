# DndStudio Evolution: разбор предложений и очередь работ

Статус: **план развития; решения и реализованные подсрезы отмечены ниже**.
Исходный разбор — 2026-12-01; актуальные состояния карточек ведутся на доске.
Источник — [new.md](new.md), прочитан полностью (455 строк). Это несколько версий
одной переписки, а не три независимых ТЗ. Последняя фраза источника обрывается;
отсутствующее продолжение не восстанавливается по предположениям.

Владелец поручил разобрать документ и распределить работу на доске. Реализация
PluginHost, смена протокола и замена БД этим разбором не начинаются. Перед каждым
срезом кода остаётся согласование конкретного плана через уведомления по AGENTS.md.
Требования из источника сохранены ниже, но противоречивые решения помечены как
открытые. Старые ADR действуют до принятия заменяющих ADR; существующие задачи
и результаты ручной проверки не переносятся в другие колонки.

## Что уже существует

| Область источника                                     | Состояние репозитория и следствие для очереди                                                                                                                         |
| ----------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| «Кода ещё нет», написать Event Store с нуля           | Уже есть CampaignEngine и атомарные event_log + SQL-проекция. EV-2.2 расширяет существующий путь, сохраняя idempotency и commit-before-broadcast                      |
| `.dndplugin v2` как новый executable формат           | `PLUGIN_FORMAT = 2`, загрузчик принимает 1/2; оба декларативны. Исполняемый формат/feature negotiation нужно определить отдельно, не переопределять уже выпущенный v2 |
| ADR `0062-hybrid-executable-plugins`                  | Номер 0062 занят принятым [инвентарём](adr/0062-items-inventory.md). Предложение получает свободный 0063 со статусом «Предложено»                                     |
| Только plugin blueprints, все instances от GM         | ADR-0062 разрешает свободные предметы без плагина, кампанийные шаблоны, дублирование и правки владельца. Сохранение либо замена этих возможностей требует ответа      |
| CAS и библиотека как новые подсистемы                 | Хэши/served assets уже в dnd-assets; библиотека — UnifiedLibrary. EV-3.3/8.2 проверяют пробелы, не создают второй CAS и проводник                                     |
| Новая UI schema                                       | Уже есть LayoutNode/SheetNode, JSON Schema, RU/EN Label, авторитетная фильтрация приватных полей. Новый авторский формат требует адаптера или согласованной миграции  |
| `ctx.creatures` с HP/AC; rquickjs внутри чистого ядра | Конфликтует с системной независимостью/чистотой ADR-0001/0005. Место runtime и обобщённый host API — отдельное решение; D&D facade остаётся в плагине                 |
| Void только GM / только Owner для retroactive         | В источнике две политики, а текущие роли gm/co_gm/player/spectator не содержат Owner. Нужна явная матрица прав                                                        |

Основания: [model.rs](../crates/dnd-plugin/src/model.rs),
[event.rs](../crates/dnd-protocol/src/event.rs),
[engine.rs](../crates/dnd-db/src/engine.rs),
[event_log.rs](../crates/dnd-db/src/campaign/event_log.rs),
[assets](../crates/dnd-assets/src/lib.rs),
[UnifiedLibrary](../apps/desktop/src/features/library/UnifiedLibrary.tsx),
[sheet model](../apps/desktop/src/shared/sheet/model.ts),
[ADR-0023](adr/0023-plugins-and-rule-systems.md),
[ADR-0049](adr/0049-character-visibility.md),
[ADR-0050](adr/0050-randomness.md), [ADR-0051](adr/0051-runtime-version.md),
[ADR-0052](adr/0052-execution-stages.md), [ADR-0054](adr/0054-model-boundaries.md).

## Границы и последовательность

Текущая техническая подготовка EV-0.1:
[контракт исполнения и baseline](plugin-runtime-contract.md). Проверены реальные
пути engine/session/local; сформулированы новые гарантии и критерии исследования.
Это подготовка к решению, а не начало production runtime. Для непринятой попытки
RNG policy ещё открыта: существующий GameRng не имеет rollback. Пустому успешному
вызову нужен durable completion, которого нельзя получить из отсутствующих событий.

1. EV-0.*: зафиксировать совместимость, авторитетный runtime и модель изоляции.
   Исследование QuickJS и вариантов исполнения заканчивается измерениями и ADR,
   а не добавлением зависимости в production.
2. После решений независимы спецификация форм, модель проекта Studio, модель
   хранения и event envelope. Старые пакеты/кампании остаются baseline fixtures.
3. Event Store и upcasters — основа replay/snapshots/void; store/cache policy и
   SDK — основа подключения runtime к игре. Host нельзя подключать обходным
   IPC-путём, который обходит права, intent idempotency и commit-before-broadcast.
4. Формы и Studio собираются отдельными проверяемыми срезами. Окно/проект/редактор
   не требуют заранее разрешать network или автоматически исполнять собранный код.
5. Установка тестового пакета, corpus и local/remote сценарии проверяют интеграцию.
   Notes importer остаётся исследованием; новые изменения библиотеки — после аудита
   имеющихся возможностей и отдельного плана.

У карточек используются существующие поля title/description/files/checks/column;
новое неподдерживаемое поле `dependencies` в tasks.json не вводится. Зависимости
записаны кодами EV и реальными ID в описаниях, а также таблицей ниже. Все задачи
реализации создаются в backlog. Ни одна не объявлена выполненной из-за наличия плана.

## Требования, которые нельзя потерять при реализации

### Runtime, SDK и пакет

- TS — исходник для authoring/build; QuickJS получает определённый сборкой JS,
  а не сырой TypeScript. `server.ts`, `client.ts` и `triggers/*.ts` из источника
  должны получить разные доверительные границы. Client module не авторитет правил.
- Отдельный OS thread, очередь mpsc, backpressure, отмена, timeout, restart и
  структурированный PluginError исследуются на локальном клиенте и session-server.
  Thread и catch_unwind сами по себе не доказывают изоляцию всего процесса.
- Пределы 100 ms / 50 MB из текста — кандидаты для измерений, не обещанные гарантии.
  Проверяются бесконечный цикл, рекурсия, память, объём результата и исчерпание очереди;
  после сбоя не остаётся частичных store writes, событий или двойного расхода RNG.
- Список доступных globals, imports и host capabilities определяется allowlist.
  Freeze прототипа или удаление globalThis не считаются полной спецификацией.
  Время и случайность поступают от host; все пути Date/Math.random должны иметь
  определённый запрет. Сеть/ФС/таймеры по умолчанию недоступны; возможные исключения
  network/storage/rpc сначала проходят отдельную модель прав и доверия.
- `ctx.dice.roll`, `ctx.rng`, `ctx.journal.record`, `ctx.store`, `ctx.cache` покрываются
  SDK types и runtime validation. Правила HP/AC/isAlive/applyDamage и nat 1/20
  принадлежат конкретной системе/плагину. Произвольный plugin journal payload не
  становится авторитетным Event без проверки namespace, размера, доступа и схемы.
- Dice audit записывается один раз вместе с batch; replay использует сохранённые
  результаты. Cache — производный, его наличие/TTL не должно менять итог правил.
- Раздельно фиксируются package format, pluginVersion, apiVersion, per-object
  schemaVersion и существующие protocol/runtime/storage versions. Новые поля
  манифеста, provenance событий, подпись, compatibility и Safe Mode проверяются
  до активации. Runtime и build toolchain не получают полномочия редактора Studio.

### Журнал, replay и отмена

- `touched[].before/after` из источника частичные: сравнивать нужно canonical hash
  той же затронутой проекции, а не частичный before со всем состоянием. Определить
  missing/null, arrays, удаления, object IDs/schemaVersion, safe integers, порядок
  ключей и границы batch. `STATE_DIVERGED` не должен оставлять частичную запись.
- Миграция typed full-entity events в новый envelope требует legacy fixtures;
  старый журнал не переписывается без явного плана миграции/бэкапа. Персональный
  network snapshot не является авторитетным snapshot для replay.
- Кандидаты: snapshots каждые 100 событий и scene.end; journal_seq/state_hash/
  journal_prefix_hash; fallback на полный replay при неверном prefix. Частота
  уточняется измерениями, snapshot фиксирует завершённый атомарный batch.
- `event.void`: target_seq/reason/retroactive, запрет отмены scene.end, окно после
  последней границы, зависимые события сначала. Определить scene lifecycle, права
  Owner/GM/CoGM, повтор void, отмену void, устаревшие target и зависимости.
  Инвалидировать snapshots с journal_seq >= target; сохранить журнал редактуры,
  проверку видимости, восстановление после crash и local/remote resync.
  Отдельно решить отмену seq внутри EventBatch: нельзя разорвать атомарность,
  потерять durable intent receipt/hash или повторно принять intent после reconnect.
  Replay/void восстанавливает также pending PluginRuntime (saves/reactions/movement),
  roll requests и dice audit, а не только sheet projection.
- «Зелёная зона add/remove» не даёт автоматического разрешения терять данные:
  defaults/required/references и удаление непустого поля требуют проверок. Остальные
  преобразования fail-closed; миграция и её ошибка не должны портить кампанию.
  Проверяются также bind форм, computed/resource mechanics и visibility policy;
  преобразование закреплено content hash исторического пакета, включая runtime.

### Объекты, формы и Studio

- Immutable plugin template: id/name/type/icon/description/base_stats в пакете.
  Instance: UUID, template provenance, owner, current_state в кампании через intent.
  Обновление/удаление плагина не должно терять существующие экземпляры. Вопрос о
  свободных предметах и кампанийных шаблонах вынесен отдельно.
- UI schema и макет подробно вынесены в [ui-schema.md](ui-schema.md) и
  [studio-ui-plan.md](studio-ui-plan.md). Различие JSON/YAML, readonly как widget
  либо flag, array-tags/Array и item-reference не замалчивается.
- Visibility формы не заменяет авторитетную фильтрацию payload на сервере.
  Validation min/max/required как UI hints не отменяет проверку схемы ядром.
- Пакетирование, подпись, test install и запуск — разные этапы. Авторские ключи
  не зашиваются в проект/пакет; локальный тест не обходит trust model каталога.
- Новые библиотеки rquickjs/Monaco/esbuild/js-yaml/dnd-kit названы источником как
  кандидаты. Выбор версий, совместимость и необходимость новых зависимостей
  проверяются в соответствующем срезе; сейчас зависимости не добавляются.
- CAS сохраняет исходные ассеты для export/re-processing. TTL/GC применяется только
  к восстановимому кэшу с учётом pin/references; оригиналы, пакеты и offline/replay
  данные не выселяются молча. Cross-campaign dedup не обходит права доступа.

## Покрытие исходных списков

| Последний список источника | Декомпозиция для согласования  |
| -------------------------- | ------------------------------ |
| T-1.1 PluginHost           | EV-0.1–0.3, EV-1.1             |
| T-1.2 Prelude              | EV-1.2, EV-1.4, EV-2.1, EV-3.1 |
| T-1.3 Tauri Commands       | EV-1.3                         |
| T-2.1 Event Store          | EV-2.1, EV-2.2                 |
| T-2.2 Replay & Snapshots   | EV-2.3                         |
| T-2.3 Void                 | EV-2.4, EV-2.5                 |
| T-3.1 Studio Window        | EV-5.1                         |
| T-3.2 Studio Layout        | EV-5.2, EV-5.3                 |
| T-4.1 Schema Parser        | EV-4.1–4.3                     |
| T-4.2 Palette & Canvas     | EV-4.4                         |
| T-4.3 Inspector            | EV-4.5                         |
| T-5.1 Monaco               | EV-6.1                         |
| T-5.2 Build Pipeline       | EV-1.5, EV-6.2, EV-6.3         |
| T-6.1 Corpus Runner        | EV-7.1                         |
| T-6.2 Trap 8 cases         | EV-7.2                         |
| T-7.1 CAS                  | EV-3.1, EV-3.3                 |
| T-7.2 Library              | EV-8.2                         |

Из предыдущего списка Task 1.1…5.1 дополнительно сохранены upcasters/версии
(EV-2.6), template/instance (EV-3.2), Campaign DB/Cache DB (EV-3.1),
[Import-future](Import-future.md) (EV-8.1) и спецификации/ADR (EV-0.1/4.1/5.2).
Повторные упоминания не создают дубли карточек.

## Проверки и приёмка

Для каждого среза: конкретный plan/варианты на доске → baseline → public сценарии
и фикстуры → код → targeted tests/types/format → один полный CI и desktop build
по AGENTS.md → отдельный коммит/хеш → verify. AST comparison применим к сохранению
существующей логики, а не заменяет tests нового поведения. Native/GPU, два окна,
права/подписи/remote/crash recovery проверяются отдельно; done ставит проверивший
владелец. Исследование закрывается отчётом и согласованным решением, а не наличием кода.

Выбрано продолжение с архитектуры Evolution через EV-0.1 и отдельное исследование
EV-0.2/0.3. Совместимость инвентаря и матрица void согласованы делегированными
ответами агента: [журнал решений](plugin-evolution-decisions.md). Необходимые
исправления остаются допустимы; все новые функции не объявляются условиями текущего релиза.

<!-- EVOLUTION_TASK_TABLE -->

## Карточки доски и зависимости

Родитель: **t-1dcfc70d**. Исходная декомпозиция — 34 задачи; актуальные состояния
и дополнительные подсрезы ведутся на доске.

| Код    | ID доски   | Результат                                               | Зависит от                             |
| ------ | ---------- | ------------------------------------------------------- | -------------------------------------- |
| EV-0.1 | t-9e04a71a | Согласовать ADR, совместимость и этапы Evolution        | —                                      |
| EV-0.2 | t-aceda9ca | Исследовать runtime и границу чистого ядра              | EV-0.1                                 |
| EV-0.3 | t-f2d38670 | Специфицировать sandbox, capabilities и доверие         | EV-0.1, EV-0.2                         |
| EV-1.1 | t-de953dca | Реализовать изолированный PluginHost                    | EV-0.2, EV-0.3                         |
| EV-1.2 | t-08087527 | Определить и реализовать Prelude SDK v0                 | EV-1.1, EV-2.1, EV-3.1                 |
| EV-1.3 | t-98dc2b56 | Подключить запуск плагина к авторитетному pipeline      | EV-1.2, EV-2.2                         |
| EV-1.4 | t-ca6444f9 | Обеспечить RNG и dice audit без повторных бросков       | EV-1.2, EV-2.2                         |
| EV-1.5 | t-4a17f802 | Версионировать и валидировать исполняемый пакет         | EV-0.1, EV-0.3                         |
| EV-2.1 | t-a2313e6a | Специфицировать Event envelope и touched patches        | EV-0.1                                 |
| EV-2.2 | t-4a750a98 | Расширить существующий Event Store и атомарную проекцию | EV-2.1, EV-2.6                         |
| EV-2.3 | t-c1fdf1ff | Реализовать Replay и валидируемые Snapshots             | EV-2.2                                 |
| EV-2.4 | t-9ed0db9b | Реализовать event.void и восстановление проекций        | EV-2.3, EV-2.5                         |
| EV-2.5 | t-2d716c93 | Согласовать сцены и права отмены                        | EV-0.1, EV-2.1                         |
| EV-2.6 | t-4c0293d1 | Разделить версии и добавить безопасные upcasters        | EV-1.5, EV-2.1                         |
| EV-3.1 | t-4328765b | Разделить полномочия ctx.store и ctx.cache              | EV-0.1, EV-2.1                         |
| EV-3.2 | t-535b2090 | Совместить plugin blueprints и кампанийные экземпляры   | EV-0.1, EV-1.5                         |
| EV-3.3 | t-f256bac7 | Аудировать CAS, cache lifecycle и GC                    | EV-3.1                                 |
| EV-4.1 | t-ab47a0fe | Согласовать UI Schema v0 и адаптер старых форм          | EV-0.1                                 |
| EV-4.2 | t-a57148d2 | Реализовать parser и round-trip авторских форм          | EV-4.1, EV-1.5                         |
| EV-4.3 | t-320ed7ae | Подключить renderer и серверную видимость форм          | EV-4.2                                 |
| EV-4.4 | t-eb27b1fc | Построить palette и grid canvas форм                    | EV-4.2, EV-5.2                         |
| EV-4.5 | t-a0d9861b | Реализовать inspector полей и preview                   | EV-4.4, EV-4.3                         |
| EV-5.1 | t-76c1dcd1 | Создать отдельное окно Studio и typed bridge            | EV-0.1, EV-0.3                         |
| EV-5.2 | t-6780db26 | Создать workspace model и layout Studio                 | EV-5.1                                 |
| EV-5.3 | t-3a63d40e | Добавить editor настроек и допустимых theme tokens      | EV-5.2, EV-1.5                         |
| EV-6.1 | t-a5370df3 | Подключить TS editor и SDK diagnostics                  | EV-5.2, EV-1.2                         |
| EV-6.2 | t-158a41b3 | Собрать контролируемый TS→JS→package pipeline           | EV-1.5, EV-5.2, EV-1.2                 |
| EV-6.3 | t-26bcfaa6 | Реализовать подпись и Test in Client                    | EV-6.2, EV-1.3                         |
| EV-7.1 | t-0094a998 | Построить versioned Golden Corpus runner                | EV-2.3, EV-1.4                         |
| EV-7.2 | t-f7b9dfd4 | Добавить plugin trap.dc13.dex и восемь golden cases     | EV-1.2, EV-6.2, EV-7.1                 |
| EV-7.3 | t-295dccfa | Проверить интеграцию и совместимость Evolution          | EV-6.3, EV-7.2, EV-2.4, EV-3.2, EV-4.3 |
| EV-7.4 | t-d9753b90 | Провести ручную приёмку и release go/no-go              | EV-7.3, EV-4.5, EV-5.3, EV-6.1         |
| EV-8.1 | t-6e896c01 | Исследовать импорт Markdown/Obsidian и HTML             | —                                      |
| EV-8.2 | t-536385c0 | Аудировать пробелы Library UI из нового плана           | EV-3.3                                 |

## Уведомления для решения владельцем

- **n-44d09e50d7d3** (t-9e04a71a): Evolution: с чего продолжить после разбора нового документа?
- **n-e95f8e8249c4** (t-535b2090): Evolution: сохранить свободные предметы и шаблоны кампании?
- **n-e47229cfab58** (t-2d716c93): Evolution: кто вправе отменять события и делать retroactive void?

Варианты и последствия опубликованы во вкладке уведомлений. Ответы прочитаны
и применены как делегированные решения агента по поручению владельца;
[журнал решений](plugin-evolution-decisions.md) сохраняет границы и provenance.
Ручную/native приёмку эти ответы не подменяют.

## Security contract EV-0.3

[Модель изоляции и полномочий](plugin-runtime-security.md),
[каталог adversarial проверок](plugin-runtime-security-cases.md).
Существующее catalog verification отделено от будущего execution grant;
process boundary не объявляется OS sandbox. Требования CAP/PRIV/IO/VM/CB/LIFE/
QUOTA/WIRE/REC распределены в существующие EV карточки без новых дубликатов.

## Сетевой подсрез EV-1.5a

`t-1e0b42c8` по `n-2fc26f7308a8` закрывает первую часть IO-02: bounded streaming
успешных catalog/package HTTP bodies и bounded cache read с сохранением caller
status/hash/signature policy. Общий reader переиспользуется session package path;
[README dnd-net](../crates/dnd-net/README.md) описывает caps и исключения.
EV-1.5 остаётся в работе: новый формат, execution evidence/grants и activation
ещё требуют отдельных контрактов и реализации. Остальные HTTP error/asset/export
пути и общий RSS/transport budget этим исправлением не объявляются защищёнными.

## Структурный подсрез EV-1.5c

После разделения legacy loader на модули (`t-82e22a8d`, `ea0597e`) карточка
`t-56c96130` по `n-2a5f1f4c33c7` добавляет отдельную
[инспекцию source-профиля 3](plugin-executable-source.md). Профиль content-only:
manifest/API1, обязательные пустые network/storage/rpc requests, фиксированные
server/client UTF-8 sources. Один bounded ZIP traversal и общие identity rules
переиспользуются без расширения legacy whitelist или преобразования format3→2.

Это часть EV-1.5, а не установка или runtime: результат не имеет `to_dto`, source
не компилируется/исполняется. Полный hybrid3, SDK, execution evidence/grants,
Safe Mode и activation остаются отдельными незавершёнными контрактами.

## Файловый подсрез EV-1.5d

`t-74871dbc` по `n-1386d123efb9` добавляет file API и явную команду
[`plugin-tool inspect-source`](../tools/plugin-tool/README.md). Общий bounded
file reader переиспользует прежний ingress; новый CLI выводит только JSON-сводку
source3, без исполнения/установки/подписей. Старые команды CLI разделены по
ответственностям с сохранением их аргументов, ошибок и криптографической семантики.
EV-1.5 остаётся в работе: это authoring inspection bridge, не pack3/SDK/runtime
или grant/activation contract.

## Криптографический подсрез EV-1.5e

`t-9fe9f1f7` по `n-87473b85b757` добавляет
`CatalogEntry::verify_source_package` в отдельном модуле
[`catalog/verification.rs`](../crates/dnd-plugin/src/catalog/verification.rs):
ранний лимит архива → прежняя подпись ADR-0060 → bounded source3-инспектор →
`id`/`version`/`kind`. Старый `verify_package` делегирует тому же префиксу и
сохраняет порядок и ошибки; домен подписи, формат пакета и install-политика
не менялись. Результат — диагностическая инспекция, не происхождение записи,
не membership, не evidence и не grant. EV-1.5 остаётся в работе: hybrid3,
SDK, grants, Safe Mode и activation — отдельные контракты.

## Подсрез EV-1.1: host infrastructure

`t-de953dca` по `n-3a8e50012c7f` (вариант host-infra-first, продолжение — EV-1.1b для
OS-прав) добавляет [`dnd-plugin-host`](../crates/dnd-plugin-host/README.md): helper-процесс
на вызов, обязательные бюджеты, bounded admission/backpressure/cooldown, cancel и
fencing, структурированные ошибки. Исполняется только `ExecutionTrust::InternalFixtures`;
недоверенные пакеты по-прежнему не запускаются, SDK/эффекты/RNG/wiring/Safe Mode —
отдельные задачи. ADR-0063 остаётся предложением.

## Подсрез EV-2.1: Event envelope и touched-патчи

`t-a2313e6a` по `n-8616263a7272` (вариант spec-with-canonical-patch) фиксирует
[ADR-0064](../docs/adr/0064-event-envelope.md) и добавляет чистый
[`dnd_protocol::patch`](../crates/dnd-protocol/src/patch.rs). Инвариант
`hash(before) == state_hash` из `docs/new.md` заменён проверяемым правилом: canonical
`before` сравнивается с той же проекцией текущего объекта, полное состояние не
участвует. Удаление выражается `kind: "deleted"`, а не `null`-маркером. Протокол
`v = 20`, `Event`, `EventBatch`, bindings и БД не изменены; replay/snapshots/void и
эмиссия новых событий — EV-2.2/2.3/2.4 и EV-1.3/1.4.

## Подсрез EV-2.5: сцена и окно отмены

`t-2d716c93` по `n-d5a5948f1247` (вариант policy-with-fail-closed-legacy) фиксирует
[ADR-0065](../docs/adr/0065-scene-void-policy.md) и добавляет чистую политику
[`dnd_game_core::void_policy`](../crates/dnd-game-core/src/void_policy.rs). Сцен в коде
раньше не было, поэтому `scene.end` вводится спецификацией. Кампания без маркеров
сцены fail-closed: обычный void запрещён (`no_scene_marker`), ретроактивный —
только `gm`. Матрица из 17 строк проверяется исполняемой политикой. Событие границы,
`event.void` и пересборка проекции — EV-2.2/2.4.

## Подсрез EV-3.1: границы store и cache

`t-4328765b` по `n-b859214c8b48` (вариант overlay-in-host) фиксирует
[ADR-0066](../docs/adr/0066-store-and-cache.md) и добавляет чистый модуль
[`dnd_plugin_host::store`](../crates/dnd-plugin-host/src/store.rs): staged `Overlay`
с read-your-writes, tombstone и квотами, и `CacheHints` как derived данные с TTL.
Namespace — по content hash пакета, поэтому новый контент не наследует данные старого,
а uninstall не удаляет записанное. Рантайм `ctx.store`/`ctx.cache`, схема БД и миграции —
EV-1.2/1.3. Таблица authoritative/derived — в ADR; CAS-ассеты объявлены не evictable.

## Упаковка source-профиля: EV-1.5f

`t-66bdc268`, `n-943804254309`: отдельные library directory packer и CLI pack-source
воспроизводимо создают уже инспектируемый content source3. Shared ZIP encoder
сохраняет legacy bytes; новый capped Write+Seek ограничивает полный архив, fixed
cooperative tree читается bounded handles, результат проверяет прежний inspector.
Shared CLI argument grammar/summary не меняют old inspect/pack contracts; новый
output create_new создаётся после validation, без установки/подписи/исполнения.
Filesystem TOCTOU/RSS/OS, полный hybrid3, registry/evidence/grants/activation и EV2.6
не объявляются выполненными. EV1.5 остаётся doing; детали в
[контракте source3](plugin-executable-source.md#воспроизводимая-упаковка-ev-15f).

## Authoring подпись source-профиля: EV-1.5g

`t-0abe9e99`, `n-c058584cc20c`: отдельная `sign-source` подписывает структурно
проверенный content source3 по прежнему ADR-0060, используя фактический archive hash
единственного bounded inspection read. Общие signing arguments/package signer/record
сохраняют старые sign/index contracts. Сквозной pack → sign → library verification
проверяет артефакт без установки/исполнения; index admission остаётся 1/2.
Детали и границы ключа/вывода — [source3](plugin-executable-source.md#detached-authoring-подпись-ev-15g).
EV1.5 остаётся doing: registry/evidence/grants, полный hybrid3, Safe Mode и activation
этим authoring helper не реализованы.

## Версии и upcasters: EV-2.6

`t-4c0293d1`, `n-b2d2bdbca2ea` (вариант A с правками рецензента-агента) добавляют
[ADR-0069](adr/0069-versioning-and-upcasters.md) и чистый модуль
[`dnd_protocol::versioning`](../crates/dnd-protocol/src/versioning.rs). Таксономия
шести видов версий фиксирует владельца каждой константы вместо второго инвентаря
чисел: `pluginVersion` — манифест, `apiVersion` — контракт SDK, object
`schemaVersion` — touched-патч, `PROTOCOL_VERSION` — провод, уровень миграций и
saved runtime — `dnd-db` (ADR-0051). Реестр `n → n + 1`, keyed by object kind,
применяет только контигуальные шаги; Add требует канонический default, Remove
разрешён лишь для отсутствующего/пустого поля без guard'а ссылки, механики,
видимости или bind формы; правило может быть привязано к content hash пакета.
Конверсия возвращает весь payload или отказ, без частичного результата.

Границы: схема БД, миграции, `PROTOCOL_VERSION`, wire-типы, bindings, installer,
hybrid3 и `RUNTIME_VERSION` не менялись; реестр пуст по умолчанию. Срез снимает
один гейт EV-2.2 («какая версия текущая» + безопасное преобразование); EV-1.3/1.4
дополнительно ждут EV-1.2/EV-1.1, replay/snapshots/void остаются EV-2.3/2.4.

Разделение ответственности с EV-1.5: EV-1.5 ведёт формат пакета, negotiation и
полный hybrid3; EV-2.6 ведёт таксономию версий и движок upcast. Проверки —
[корпус из 17 сценариев](../crates/dnd-protocol/tests/versioning.rs), включая
property-тест детерминизма и две обнаруженные мутации.

## Durable receipt принятого intent: EV-2.2

`t-4a750a98` (вариант A с правками рецензента-агента) добавляет
[ADR-0070](adr/0070-intent-receipts.md) и миграцию
[`0029_intent_receipts`](../crates/dnd-db/migrations/campaign/0029_intent_receipts.sql).
Принятый intent теперь оставляет строку `intent_receipt` в той же транзакции, что
`event_log` и проекция, — включая батч без событий. Именно этого не хватало: пустой
батч не писал ничего, поэтому исполняемый no-op после рестарта исполнялся заново.
`event_log` остаётся журналом событий, receipt защищён `BEFORE UPDATE`-триггером,
второй батч с тем же `intent_id` отвергается, а не перезаписывает исход.

Чтение: `accepted_intent` сначала смотрит receipt и только при промахе откатывается к
прежнему `GROUP BY` по `event_log`; `recent_intents` сортируется по `at_ms`, потому
что no-op делит `seq` с предыдущим событием. Backfill legacy берёт hash и время из
строки с максимальным `seq`. Пустой батч не сжигает `seq`, поэтому дельта ADR-0053
и `batch_seq` не меняются. Служебный батч без intent receipt'а не пишет.

Границы: схема кампании изменилась одной таблицей, индексом и триггером;
`PROTOCOL_VERSION`, wire-типы, bindings, публичный Rust API и экспорт (VACUUM INTO)
не менялись. Patch precondition (`check_before`, ADR-0064) намеренно перенесён на
отдельный срез с первым producer'ом патчей — дополнение к ADR-0064. Проверки —
[8 сценариев](../crates/dnd-db/tests/intent_receipts.rs) плюс существующие engine,
queries, pending и local_server (включая `storage_failure_changes_nothing`).

## Журнальный checkpoint: EV-2.3

`t-c1fdf1ff` (вариант A с правками рецензента-агента) добавляет
[ADR-0071](adr/0071-journal-checkpoints.md), чистый модуль
[`dnd_game_core::state_checkpoint`](../crates/dnd-game-core/src/state_checkpoint.rs),
хранение [`campaign/checkpoints.rs`](../crates/dnd-db/src/campaign/checkpoints.rs) и
миграцию [`0030_state_checkpoints`](../crates/dnd-db/migrations/campaign/0030_state_checkpoints.sql).

Рецензент нашёл блокирующее: «replay с нуля == state» в этом коде ложно, потому что
`CampaignDb::create` пишет имя кампании и локального GM прямо в таблицы, без событий.
Поэтому введён genesis-якорь: `create` пишет baseline-checkpoint на `seq 0`, а `replay_from`
переигрывает события от базы. Playback (`sounds`) исключён из канонического состояния — он
применяется `evolve`, но не проецируется, и кампания открывается в тишине. Safe Mode не пишет
checkpoint: урезанное состояние не должно стать авторитетным.

`state_hash` — SHA-256 канонического `GameState`; `prefix_hash` — rolling-цепочка по точным
байтам `event_log`, поэтому апгрейд serde не ломает её. Запись — по кадентности
`every(100, 3)` после коммита, отдельной транзакцией: сбой checkpoint не откатывает батч.
Проверка цепочки — отдельная операция, не на каждом открытии. Проекция остаётся путём
загрузки; checkpoint — база восстановления и свидетель согласованности.

Три «снимка» разведены: сетевой `Snapshot`/`personal_snapshot` (вид), дельта-база сессии
(`session/replay.rs`) и журнальный checkpoint. Границы: protocol, wire, bindings и
`RUNTIME_VERSION` не менялись; `GameState` получил `Serialize`/`Deserialize` только для
checkpoint'ов. `scene.end`-каденция отложена до событий сцены (EV-2.4). Для кампаний до
миграции 0030 история до первого checkpoint'а честно объявлена непроверяемой. Проверки —
[9 сценариев](../crates/dnd-db/tests/state_checkpoints.rs) и 7 unit-тестов ядра.

## Пересборка проекции: EV-2.4a

`t-9ed0db9b` (вариант B с обратным порядком, как предложил рецензент-агент) добавляет
[ADR-0072](adr/0072-projection-rebuild.md) и
[`CampaignDb::rebuild_projection`](../crates/dnd-db/src/campaign/rebuild.rs). Причина
порядка: void нельзя выразить инкрементально, а если сначала добавить `EventVoided`
no-op'ом, `commit()` успеет записать checkpoint с до-void состоянием и валидной
цепочкой — отравленная база восстановления.

Пересборка в одной транзакции очищает 20 таблиц, производимых событиями, и переигрывает
журнал через тот же `project_event` с сохранённым `created_at`, пропуская заданные
последовательности. Журнал, receipt'ы, checkpoint'ы и очередь не трогаются; `seq` и окно
идемпотентности остаются валидны. Главный тест — построчное совпадение всех таблиц до и
после пересборки с пустым void-набором.

`users`, `chat_messages`, `dice_rolls` и `campaign_meta` — история и genesis, а не
производное состояние: пересборка их не очищает и не переигрывает их события. Это не
оговорка, а проверенная граница: `users` связан с чатом через `ON DELETE SET NULL`, и
очистка стёрла бы авторство в append-only таблице. Отмена истории чата остаётся отдельным
решением о приватности.

EV-2.4b (протокол `Intent::VoidEvent`/`Event::EventVoided`/`Event::SceneEnded`, bump
`PROTOCOL_VERSION`, bindings, watermark и resync) не начат и ждёт этого среза. Проверки —
[7 сценариев](../crates/dnd-db/tests/projection_rebuild.rs); схема БД не менялась.

## Отмена батча: EV-2.4b

`t-5086b7b6` (дочерний к `t-9ed0db9b`) добавляет [ADR-0073](adr/0073-void-batch.md):
`Intent::VoidBatch`/`Event::EventVoided` с диапазоном и `Intent::CloseScene`/`Event::SceneEnded`,
`PROTOCOL_VERSION` 21, перегенерированные bindings. Единица отмены — батч: каскад есть один
факт, и отмена его половины оставила бы состояние, которого не производило ни одно правило.
Граница сцены — всегда единственное событие своего батча.

Путь исполнения не идёт через `commit()`: событие отмены пишется журналом, затем удаляются
checkpoint'ы поверх отменённых фактов, затем проекция пересобирается и память перезагружается.
Иначе cadence-checkpoint зафиксировал бы до-отменённое состояние с валидной цепочкой.
`evolve` не меняет состояние на этих событиях, поэтому `state_hash` и `STATE_FORMAT_VERSION`
остаются прежними.

Авторизация: роль → форма → существование → частичная отмена → любая граница в диапазоне →
политика ADR-0065. Оракул зависимостей фазы 1 — «нет выжившего более позднего факта»;
точный граф требует touched-патчей (`t-14803f7b`), и это названная деградация. Повторная
отмена возвращает `Accepted` с пустым батчем и не пишет второй `EventVoided`.

Клиент не применяет отмену инкрементально: `applyBatch` отвечает `null` на батч с
`EventVoided`, и вызывающий берёт свежий snapshot. `EventVoided` виден только GM-ролям.
Проактивный resync/watermark и полная ретро-матрица — отдельные срезы. Проверки —
[10 сценариев](../crates/dnd-db/tests/void.rs); схема БД не менялась.

## Бросок из переданной энтропии: EV-1.4a

`t-ca6444f9` (вариант A с правками рецензента-агента) добавляет
[ADR-0074](adr/0074-dice-entropy.md): `ctx.dice.roll` бросает из pad'а, который передал
вызывающий, а хост пересчитывает каждый бросок теми же функциями `dnd-dice` и сравнивает
`Roll` целиком — грани, модификатор и итог. Сверка по `total` пропустила бы подмену граней
с одинаковой суммой.

Рецензент нашёл то, чего не было в плане: свежий pad на каждую попытку превращает
`if (roll !== 20) throw` в гарантированный реролл. Поэтому pad обязан быть функцией от
`(intent_id, attempt)` и секрета хоста, а хост помнит отпечаток pad'а по
`(campaign, attempt)` и отвергает другой pad для того же ключа (`dice_entropy_reused`).
Durable-версия этого свойства — обязанность адаптера (pad из сохранённого секрета), а не
обещание данного среза.

`ctx.rng.next` остаётся отказом: сырой `u64` — не игровой факт. `SDK_VERSION` 0→1,
`REQUEST_VERSION`/`REPORT_VERSION` 3→4 (кадр получил `dice_pad`, отчёт — `dice_draws`);
`PROTOCOL_VERSION` не менялся. Граница крейтов расширена одним ребром
`dnd-plugin-host → dnd-dice` с обоснованием в allowlist.

EV-1.4 остаётся в работе: аудит броска в кампании, «ровно один раз в атомарном batch» и
политика терминальности отказа — EV-1.4b, после EV-1.3. Проверки —
[8 сценариев](../crates/dnd-plugin-host/tests/dice.rs) и 4 unit-теста; схема БД не менялась.

## Подсрез EV-1.3a: хранение store/journal-фактов

`t-11cf2d73`, `n-b1a9a4a7a363`, [ADR-0075](adr/0075-plugin-store-facts.md):
доведены начатые protocol/core/DB факты, final quotas и общий batch budget,
транзакционная validation/projection, load/replay/hash и приватность store.
Protocol22/state2/schema31 различаются; миграция после backup инвалидирует старые
derived checkpoints, не меняет историю/receipts/pending. Invoke остаётся fail-closed.
Это persistence фундамент через существующие internal event APIs; guest adapter,
SDK effect conversion, async fencing, terminal outcomes и durable dice audit ещё
не подключены. EV-1.3 остаётся doing, EV-1.4b и ручная/native приёмка отдельно.

## EV1.3b и EV1.3c

- EV1.3b (t-a48e9ed0, коммит 8b2f66c): мост ADR-0076 реализован; он готовит только данные и не даёт полномочий, не включает автоматический кэш или броски.
- EV1.3c (текущая задача): модуляризация движка по ADR-0077; полный госте-вызывающий путь остаётся отдельным срезом.

## Подсрез EV-1.3d: запуск плагина через авторитетный путь

`t-98dc2b56` по `n-cfbd6162bfd5` (вариант runner-no-ui) добавляет крейт
[`dnd-plugin-runner`](../crates/dnd-plugin-runner/README.md) и метод
`CampaignEngine::commit_plugin_run` ([ADR-0078](../docs/adr/0078-plugin-run-orchestration.md)).
Порядок: полномочие → recall → сверка `archive_sha256` → гость с персональным `ctx.view` →
проверка эффектов → один коммит с receipt. Пустой результат гостя получает durable receipt,
поэтому повтор после рестарта не исполняет гостя снова. `ctx.cache` не пишется (производный),
`ctx.dice.roll` подключается следующим подсрезом EV-1.4b (см. ниже), пользовательские пакеты
не запускаются (`InternalFixtures`). IPC/WS-обвязка отдельным срезом не даёт поведения: оба
пути уже fail-closed в `apply`, пока нет загрузки пакета (EV-1.5). Родитель EV-1.3 остаётся doing.

## Подсрез EV-1.4b: аудит броска (архитектура принята, реализация не подтверждена)

`t-ca6444f9` по `n-fd8c72b0bdd3` (вариант audit-as-event) фиксирует
[ADR-0079](../docs/adr/0079-plugin-dice-audit.md). Бросок гостя пишется фактом
`Event::PluginDiceRolled { plugin_sha256, draws }` в той же авторитетной транзакции,
`evolve` и проекция — no-op; сырой аудит виден только GM/CoGM, игроки и наблюдатели
получают `Redacted`. Энтропия — новые 256 байт из OS CSPRNG на каждую попытку: ни seed,
ни pad не хранятся, поэтому броски непредсказуемы, а воспроизводимость принятого
результата даёт durable receipt, а не повторный бросок. Порядок store → dice → journal.
Провод — `PROTOCOL_VERSION` 24; новых таблиц, миграций и изменения схемы нет.

Реализовано и проверено: 5 unit-тестов энтропии с внедряемым источником, 4 сценария
аудита на реальном SQLite и helper, adapter-тест порядка фактов, полный CI 1155 Rust /
1299 frontend. Сетевой/IPC-путь, установка source3-пакета, grants и activation остаются
отдельными работами. `ctx.rng.next` по-прежнему отказывает; `InternalFixtures` —
единственный исполняемый класс пакетов.

## Подсрез EV-7.1: golden corpus

`t-0094a998` по `n-8507b39f386b` (вариант runner-lib-and-cli) добавляет
[ADR-0080](../docs/adr/0080-golden-corpus.md) и инструмент
[`tools/golden-corpus`](../tools/golden-corpus/README.md): JSONL-фикстура = заголовок с
версиями (`format`, `hash_version`, protocol/api/object/plugin) + события + литеральное
ожидание `final_state_hash`. Runner пересчитывает и сравнивает, но никогда не выводит
ожидание тем же алгоритмом; `record` печатает строку в stdout и не правит файл. Неизвестные
`hash_version`/`format`/поля отвергаются. Стартовый корпус: часы/метаданные, персонаж и лист,
void/scene как факты журнала (состояние не меняют). 19 тестов, включая порчу события, порядка
и хеша; мутация сравнения валит прогон. Запускается как обычный `cargo test` в `local-ci.sh`.
Реальные D&D-сценарии и 8 кейсов `trap.dc13` остаются EV-7.2.

## Подсрез EV-1.5b: пакет как источник запуска

`t-4a17f802` по `n-37571d35eea7` (вариант loader-fail-closed) добавляет
[ADR-0081](../docs/adr/0081-installed-package-source.md): `installed::load_installed` читает
`assets/plugins/<sha>.dndplugin`, сверяет хеш файла с записанным в кампании и строит
`AllowedSource` с новой ступенью `ExecutionTrust::UntrustedPackage`. Хост отвергает эту
ступень до спавна helper'а (`untrusted_source`), потому что OS-права — EV-1.1b, а grant/
evidence — EV-1.5c. Путь «пакет → запуск» теперь существует и покрыт тестами на реальном
source3-пакете; открытие исполнения — одна проверка, а не новая архитектура.

## Подсрез EV-1.1b: стартовый probe

`t-de953dca` по `n-965b57ed2c1b`. Проверка репозитория: `unsafe_code = "forbid"` не
переопределяется, а rlimits, prctl, seccomp, закрытие fd и `kill(-pgid)` требуют unsafe.
Реализован безопасный максимум — [ADR-0082](../docs/adr/0082-startup-probe.md):
helper сообщает фактические cwd/окружение/pgid/открытые fd, родитель сверяет их через
`Host::require_hardened_startup()`. Проверка opt-in, потому что сборка действительно
наследует дескрипторы; строгий хост падает с `unsandboxed`, и это доказательство, что probe
не декоративный. `UntrustedPackage` остаётся закрытым: наблюдение не заменяет запрет.
Снятие гейта требует решения об исключении из `unsafe_code` (вариант B плана).

## Подсрез EV-3.2: blueprints и экземпляры

`t-535b2090` фиксирует [ADR-0083](../docs/adr/0083-blueprints-and-instances.md) и чистую
политику [`dnd_game_core::blueprint`](../crates/dnd-game-core/src/blueprint.rs): blueprint
несёт provenance с content hash, создают только GM/Co-GM, экземпляры независимы, а
uninstall/upgrade/отсутствующий пакет делают шаблон неразрешимым, но не удаляют и не
переписывают экземпляр. Свободные предметы и кампанийные шаблоны ADR-0062 сохраняются;
схема хранения не менялась.

## Подсрез EV-4.3a: видимость полей формы

`t-320ed7ae` по `n-22cd34fafedb` (вариант policy-first) добавляет
[ADR-0085](../docs/adr/0085-form-field-visibility.md) и
[`dnd_game_core::form_visibility`](../crates/dnd-game-core/src/form_visibility.rs): матрица
`all`/`owner`/`gm` × gm/co_gm/owner/игрок/зритель и `filter_sheet`, который копирует только
разрешённые листья, поэтому скрытое поле отсутствует в payload, а не скрыто в UI. 6 тестов на
фактическом JSON, мутация фильтра валит три из них. React-рендерер и readonly/computed —
EV-4.3b.
