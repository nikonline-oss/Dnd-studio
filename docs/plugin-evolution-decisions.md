# Evolution: журнал согласованных направлений

Дата: 2026-12-01. Связанные [план](plugin-evolution-plan.md),
[ADR-0063](adr/0063-hybrid-executable-plugins.md),
[технический контракт](plugin-runtime-contract.md),
[план стенда](plugin-runtime-spike-plan.md).

Владелец поручил отдельному агенту читать уведомления и отвечать после проверки.
После напоминания «а нет агента который на них отвечает?» снято введённое root
ограничение на автоматическую рецензию этих трёх вопросов. Ответы явно помечены
как агентские по поручению владельца. Они не являются native/ручной приёмкой и
не отменяют конкретный план перед новым срезом кода.

| Уведомление    | Выбранный вариант              | Применение                                                                                                                       |
| -------------- | ------------------------------ | -------------------------------------------------------------------------------------------------------------------------------- |
| n-44d09e50d7d3 | evolution-architecture-first   | EV-0.1 → отдельный исследовательский срез EV-0.2/0.3; не начинать параллельный новый Event Store                                 |
| n-e95f8e8249c4 | preserve-free-and-plugin-items | Сохраняются free items, campaign templates, duplicate и текущая матрица редактирования; plugin blueprints добавляются совместимо |
| n-e47229cfab58 | gm-cogm-normal-gm-retro        | Целевая матрица void: ordinary GM/CoGM, retroactive GM; player/spectator не получают void, новая Owner identity не нужна         |

## Совместимость предметов

ADR-0062 остаётся действующим: кампании без системы, свободные предметы,
изменяемые кампанийные шаблоны, независимые копии и права владельца не убираются.
Immutable plugin blueprint имеет package/content/version provenance, но не
делает существующий campaign template неизменяемым. Upgrade/uninstall/missing
source не должны удалять instance либо незаметно менять его данные.
Точный provenance/schema/upgrade policy и fixtures — будущий EV-3.2, не сделанная миграция.

## Отмена

EV-2.5 (`t-2d716c93`, `n-d5a5948f1247`) закрепил исполняемую политику этой матрицы:
[ADR-0065](adr/0065-scene-void-policy.md), `dnd_game_core::void_policy`. Кампания без
маркеров сцены fail-closed; ретроактивная отмена — только `gm`, Co-GM её не получает.

Политика зафиксирована в ADR-0065 и исполняется `void_policy`; персонализированная
матрица проверяется fixtures. Scene lifecycle,
batch boundaries, dependencies, durable receipts, pending runtime, privacy и
crash/reconnect semantics остаются работой этих задач. Наличие ответа не означает,
что текущий протокол уже поддерживает void.

## Технические предпосылки исследования

Подтверждена техническая база n-1bf0295a81b8: guest executor вне pure game-core,
недоверенные staged effects, один authoritative transaction/receipt path,
pinned package identity, generation/read-version fencing и отсутствие скрытого
VM heap state. Точные boundaries будущего runtime и guarantees определяются
исследованием, а не утверждаются без измерений.

Package formats1/2 и legacy PayloadHash остаются неизменными. Номер нового
исполняемого формата и API contracts явно отложены в EV-1.5 после результатов
EV-0.2/0.3. Production activation, DB/effects, no-op receipt/RNG policy,
offline/Safe Mode integration и доверие не входят в измерительный стенд.

Статус полного ADR-0063 остаётся «Предложено» до завершения исследовательских
решений. Следующий кодовый срез проходит отдельный конкретный план на доске.
Повторная доставка ID сверяет сохранённые answer/resolution и хеши, не создаёт
новые задачи и не повторяет уже выполненные изменения.
