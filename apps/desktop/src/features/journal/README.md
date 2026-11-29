# Редактор журнала

`JournalEditor.tsx` выбирает явный entryId либо selectedJournalId, загружает запись
и монтирует Editor с key=entry.id. Версия не сбрасывает локальное состояние.

| Модуль                   | Ответственность                                                |
| ------------------------ | -------------------------------------------------------------- |
| `JournalEntryEditor.tsx` | Все шесть state, два ref, три effects, save/update и сборка UI |
| `journalEditorTypes.ts`  | Content/picking/ref/callback contracts и debounce 2000 мс      |
| `JournalHeader.tsx`      | Заголовок, inline rename, preview и открытие picker            |
| `JournalPickers.tsx`     | Picture/element/compendium диалоги и прежние вставки           |
| `JournalActions.tsx`     | GM access controls, delete и немедленный closeTab              |
| `JournalConflict.tsx`    | ApplyMine/Discard с прежними state/save callbacks              |
| `JournalContent.tsx`     | Ветки TableGrid/Markdown/CodeEditor с прежним editor ref       |

Новые UI компоненты не создают hooks/state/query/mutation. Общие TableGrid,
CodeEditor, InlineEdit, ElementPicker, LinkPickerDialog и Markdown сохраняют свой
код и lifetime. DRAFT_DEBOUNCE_MS сохраняет реэкспорт из JournalEditor.

Autosave остаётся единым блоком у Editor: draft??entry.table??entry.markdown,
таймер после ввода с deps draft/conflict/entry.version и прежним cleanup. Pending
ref обновляется passive effect каждый render; unmount сохраняет последний committed
draft только без конфликта. Успех очищает только current===saved, включая identity
таблицы, поэтому новый ввод во время запроса сохраняется. Только stale_version
открывает conflict; ApplyMine использует текущую версию, Discard очищает draft.
ErrorText сохраняет приоритет конфликта и прежнюю ошибку mutation после discard.

Общий [journalUpdateRequest.ts](../../shared/game/journalUpdateRequest.ts) используется
в четырёх местах: saveText/metadata Editor, rename/access библиотеки. Тип patch
выведен из Intent, id/version — из JournalEntryMeta. Четыре nullable поля получают
значение через ?? null; false/пустая строка сохраняются. Optional table опускается
при undefined, а null/object передаются без копии. Content save передаёт явную
захваченную version; metadata берёт прежний текущий DTO. Guards/trim/no-op/focus,
callbacks и порядок команд остаются у вызывающего кода.

Picture alt и обычные asset/audio/playlist ссылки сохраняют разные преобразования
имени. linkMarkdown общий для element links. Compendium вставляется через ref
в текст либо через pendingLink в активную cell таблицы с прежним onInserted.
По отдельному решению n-ff04b0ddf924 добавлены семь недостающих RU/EN переводов
journal.linkTargets.* и compendiumPick.select. Подписи вкладок, элементов,
combobox и пустой option локализованы; логика query/выбора/Markdown сохраняется.

Общий render/IPC стенд — `journalTestSetup.tsx`, adapter editor/ref —
`journalTestCodeEditor.tsx`. Исходные `journal.test.tsx` переиспользуют их.
`JournalEditor.state.test.tsx` проверяет роли/entry/key/version/metadata/delete,
`JournalEditor.draft.test.tsx` — debounce/in-flight/conflict/unmount/text/table,
`JournalEditor.insert.test.tsx` — picker/ref/форматы и активную cell. Новые сценарии
прошли на исходнике и после переноса; реальные CodeEditor/Markdown/ElementPicker
и library проверяются тем же целевым прогоном. Ручная/native приёмка выполняется
владельцем отдельно.

`LinkPickerDialog.i18n.test.tsx` проверяет реальные RU/EN вкладки, четыре вида
элементов, accessible label/placeholder компендиума, вставку Markdown и закрытие
окна. Десять регрессий воспроизведены с падением до перевода и прошли после него;
после каждого теста восстанавливается EN.
