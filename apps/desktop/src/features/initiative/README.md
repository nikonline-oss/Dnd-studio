# Трекер инициативы

`InitiativePanel.tsx` выбирает карту и данные snapshot, проверяет наличие данных
и соединяет roster, команды и UI. Его прежние подписки и submit сохраняются.
Truthy scopeMapId выбирает только scopedMap; иначе действует общий useShownMap.
Selector mapTokens оставляет id/name/layer/character_id, без координат токенов.

| Модуль                  | Ответственность                                                       |
| ----------------------- | --------------------------------------------------------------------- |
| `initiativeRoster.ts`   | Order/current/unrolled, life и ownership; чистые вычисления из DTO    |
| `turnOrder.ts`          | Общий порядок инициативы, sort_order и id; без изменения правил ядра  |
| `initiativeCommands.ts` | Newcomers, последовательности start/add/roll и end/remove             |
| `InitiativeStart.tsx`   | Запуск боя с одним combat UUID и последовательным добавлением токенов |
| `InitiativeHeader.tsx`  | Раунд, текущий участник и массовые/подтверждаемые команды             |
| `CombatantRow.tsx`      | Отметка хода, avatar, число инициативы, roll/remove                   |
| `NextTurnButton.tsx`    | Собственный submit/pending/error и combat.version для next turn       |
| `InitiativeInput.tsx`   | Собственный submit/draft, валидация целого и commit через blur        |

Dead NPC скрывается, dead PC остаётся с отметкой. Ownership/current/canPassTurn
используют прежние данные; окончательные права проверяет ядро. Roster и фабрика
команд не создают hooks, state, subscriptions или mutations. Общие tokenLook и
ConfirmButton/ConfirmDelete переиспользуются, включая прежние подтверждения.

Sequence выполняет callbacks по одному; первый отказ останавливает остаток и
попадает в submit.error панели. UUID add генерируется внутри выполняемого callback;
все add получают тот же UUID созданного боя. Имена/DTO/версии захватываются прежними
callbacks. Пакеты end/remove используют данные callback подтверждения.

В согласованном срезе newcomers сохраняет прежнюю границу present: при действующем
бое ему передаётся отфильтрованный order. Это оставляет известный исходный дефект:
скрытый dead NPC уже состоит в бою, но его токен предлагается добавить повторно;
ядро отклонит дубликат. Исправление этого поведения требует отдельного решения
владельца, до него рефакторинг сохраняет исходную семантику.

Input получает row key=id и вложенный key=version. Смена версии сбрасывает только
его draft, смена имени при той же версии сохраняет ввод. Trim/empty→null/Number,
safe integer guard, same-value no-op, Enter через blur и Escape reset прежние.
Его mutation остаётся независимой от панели и NextTurnButton, включая прежнюю
маршрутизацию ошибок. Новые Start/Header/Row не создают hooks или state.

`initiativeTestSetup.tsx` — общий render/IPC стенд исходных и новых public тестов.
`initiative.test.tsx` и `turnOrder.test.ts` сохраняют основные проверки;
`InitiativePanel.roster.test.tsx` проверяет scope/роли/данные/dead/ownership,
`InitiativePanel.commands.test.tsx` — последовательность/версии/отказы/подтверждения,
`InitiativePanel.input.test.tsx` — валидацию/draft/lifetime/независимые mutations.
Новые сценарии прошли на исходнике и после переноса; связанный GmPanel проверяется
тем же целевым прогоном. Ручная/native приёмка выполняется владельцем отдельно.
