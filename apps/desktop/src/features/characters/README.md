# Список персонажей и lifecycle-запросы

[CharacterList.tsx](CharacterList.tsx) координирует локализацию, NavSection,
VirtualList, меню и диалоги с прежними условиями отображения.

| Модуль                                                         | Ответственность                                                             |
| -------------------------------------------------------------- | --------------------------------------------------------------------------- |
| [useCharacterListController.ts](useCharacterListController.ts) | Три local state, campaign/submit/selection/snapshot selectors, create guard |
| [characterListMenuItems.ts](characterListMenuItems.ts)         | Чистая сборка меню из captured DTO и текущих role/pending значений          |
| [CharacterListToolbar.tsx](CharacterListToolbar.tsx)           | PC/NPC actions без новых state и DOM wrappers                               |
| [CharacterListRow.tsx](CharacterListRow.tsx)                   | Avatar/name/status, inspector selection, context и HTML drag                |
| [CharacterDeleteDialog.tsx](CharacterDeleteDialog.tsx)         | Captured delete DTO, прежние pending/error/dismissal/onSuccess правила      |
| [characterLifecycleRequest.ts](characterLifecycleRequest.ts)   | Только общий kind/id/expectedVersion для пяти lifecycle intents             |

Порядок трёх state (menu/deleting/creating) и остальных hooks сохранён.
Menu/deleting хранят CharacterDto, не только id: snapshot не подменяет захваченные
name/version. При смене role/snapshot новых reset/effects нет. Список сохраняет
VirtualList, NAV_ROW_HEIGHT, getKey=id, row keys, scroll/focus и прежний DOM.

Background context только preventDefault; row context выполняет
preventDefault → stopPropagation → selectCharacter → setMenu. Click выбирает
inspector, Open sheet читает актуальный метод selection store при выборе.
Draggable/title остаются GM-only; внутри onDragStart новый guard не добавлен:
прежние CHARACTER_DRAG_TYPE/id и effectAllowed=copy сохраняются.

Общий lifecycle request применяется в трёх list paths и у transition buttons
[CharacterEditor.tsx](CharacterEditor.tsx). Тип kind выведен из Intent и включает
только submit/approve/return/archive/delete. Helper не проверяет права, не генерирует
UUID и не управляет callbacks. List использует captured DTO/version, editor —
текущие данные. Guards списка и ownership rules редактора остаются разными.
В редакторе только сужен тип transitions.intent и заменён sender этих кнопок;
остальные send/update/owner/raw sheet запросы сохраняют прежний код.

[CreateCharacterDialog.tsx](CreateCharacterDialog.tsx) сохраняет свой submit,
state/kind/default-name/typed/UUID/owner/trim и onCreated → onClose. Parent и child
pending не объединяются, key для сброса диалога не добавлен. Delete Dialog закрывается
на успехе, отказ оставляет ошибку в двух прежних местах. При pending header/Escape/
backdrop блокируются dismissible, но footer Cancel остаётся доступен как раньше.

[characterListTestSetup.tsx](characterListTestSetup.tsx) переиспользуется прежними
characters.test.tsx и тремя новыми public test files. Adapter CodeMirror/layout —
[characterTestCodeEditor.tsx](characterTestCodeEditor.tsx). Исходные describe assertions
не изменены. 43 новых сценария прошли на исходнике и после переноса; вместе с
существующими character/system/selection/VirtualList/map drop tests — 100:

- [CharacterList.navigation.test.tsx](CharacterList.navigation.test.tsx): роли,
  menu order, inspector/open/drag, avatar/hidden name, row identity и virtualization.
- [CharacterList.lifecycle.test.tsx](CharacterList.lifecycle.test.tsx): реальные
  list/editor packets, captured/current versions, delete confirmation/errors/pending.
- [CharacterList.create.test.tsx](CharacterList.create.test.tsx): toolbar/context
  PC/NPC, create/selection, kind/default-name/draft lifetime и parent/child pending.

Create/Compendium template semantics, shared Dialog/VirtualList/selection, sheet
validation/actions, ядро/ACL/протокол/i18n этим срезом не меняются. Реальный drag,
scroll и focus в native приложении проверяет владелец.

## Редактор персонажа

[CharacterEditor.tsx](CharacterEditor.tsx) выбирает explicit/selected id, показывает
прежний empty hint и монтирует CharacterEntryEditor с key=character.id и inTab.
SheetProblem сохраняет реэкспорт из wrapper для существующих callers/tests.

| Модуль                                                         | Ответственность                                                                  |
| -------------------------------------------------------------- | -------------------------------------------------------------------------------- |
| [CharacterEntryEditor.tsx](CharacterEntryEditor.tsx)           | Прежний Editor: hooks, права, users/rules, generic send, transitions и сборка UI |
| [RawCharacterSheet.tsx](RawCharacterSheet.tsx)                 | Собственные mutation/draft/validation/save/error, key=character.version          |
| [sheetProblem.ts](sheetProblem.ts)                             | Прежняя JSON/object/safe-integer проверка без новых правил                       |
| [CharacterMetadata.tsx](CharacterMetadata.tsx)                 | Name/kind/status/owner DOM и прежние права/callbacks                             |
| [CharacterSheetContent.tsx](CharacterSheetContent.tsx)         | Conditions/SystemSheet/GiveItem/raw branches и прежние keys                      |
| [CharacterLifecycleButtons.tsx](CharacterLifecycleButtons.tsx) | Прежние filtered transitions/order/pending/callbacks                             |
| [characterEditorTypes.ts](characterEditorTypes.ts)             | Общие sheet props и transition contract без копии DTO                            |
| [characterUpdateRequest.ts](characterUpdateRequest.ts)         | Общий envelope rename/raw/SystemSheet: nullable name/sheet_json и version        |

Три UI-модуля stateless. Editor сохраняет порядок hooks/derived permissions и свой
submit; RawCharacterSheet сохраняет независимый submit и state. Версия сбрасывает
raw draft/error, но не весь editor/InlineEdit; смена character.id сбрасывает весь
editor. Raw component остаётся keyed по версии на обеих branches.

Update helper берёт id/version из переданного DTO и name/sheet_json через ??null,
сохраняя пустые строки. Trim/no-op остаётся InlineEdit, JSON validation — raw sheet,
JSON.stringify(next) — SystemSheet. В SystemSheet изменён только onChange packet:
parseSheet/useMemo/query key/options/resources/layout/actions/roll остаются прежними.
SystemSheet.parseSheet не объединён с sheetProblem, поскольку у него другая policy.

[CharacterEditor.state.test.tsx](CharacterEditor.state.test.tsx),
[CharacterEditor.raw.test.tsx](CharacterEditor.raw.test.tsx) и
[CharacterEditor.system.test.tsx](CharacterEditor.system.test.tsx) проверяют 29
публичных сценариев до/после переноса. Вместе с прежними character/selection/sheet/
CodeEditor тестами — 129. Общий characterListTestSetup дополнен snapshot/IPC reply
и rerender controls, прежние defaults/describe assertions сохраняются. Проверены
wrapper identity, роли, metadata/owner/update packets, raw validation/version
reset, независимые pending/errors, system layouts, conditions/items/roll paths.
Ручную/native приёмку focus и system sheet выполняет владелец.
