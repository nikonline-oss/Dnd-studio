# Чат

`ChatPanel.tsx` соединяет данные кампании, общую/личную ленту, историю, статистику
и отправку. Он остаётся единственным владельцем input/feed/older/noMore/localError,
bottom ref, прежних selectors/memo/effect и двух mutations — submit и history.

| Модуль               | Ответственность                                                 |
| -------------------- | --------------------------------------------------------------- |
| `chatInput.ts`       | ChatInput и разбор текста, `/r`/`/roll`, `/gr`/`/gmroll`        |
| `ChatFeedTabs.tsx`   | Три вкладки и общий локальный тип ChatFeed                      |
| `ChatComposer.tsx`   | Форма, controlled input, имя персонажа и pending кнопки         |
| `ChatLine.tsx`       | Строка сообщения, sender/time/hidden и подписка на system rules |
| `chatSystemText.ts`  | Локализованный текст всех видов SystemMessage                   |
| `RollView.tsx`       | Выражение, знаки terms, кости/kept, константы и итог            |
| `personalFeed.ts`    | Фильтр уже разрешённых сообщений по участнику/персонажам        |
| `RollStatistics.tsx` | Авторизованные сервером агрегаты и собственный query lifetime   |

`parseChatInput` и ChatInput сохраняют реэкспорт из ChatPanel. Неизвестная slash-команда
остаётся текстом; пустая expression не отправляется. Trim, регистр и multiline
сохраняют прежние правила. Скрытый бросок разрешён интерфейсом GM/CoGM; rollAs
использует выбранного персонажа мастера или владельца. Окончательные права проверяет
ядро. UUID, payload и очистка input только в onSuccess остаются у координатора.

История объединяет older и recent через Map: порядок первого появления id,
содержимое recent имеет приоритет. Курсор берётся из общей ленты до фильтра mine;
страница меньше 50 устанавливает noMore. Прокрутка зависит от recent.length/feed,
загрузка истории сама её не запускает. Черновик и история живут при переключении
на статистику; сама статистика по-прежнему монтируется условно. Ошибки остаются
после формы в прежнем порядке, с приоритетом submit.error перед history.error.

Новые вкладки и форма получают значения/setters/handlers/t от координатора и
не создают state, subscriptions, mutations или effects. ChatLine сохраняет свою
подписку на system rules; labelText из shared переиспользуется для системных меток.
SystemSheet сохраняет собственные правила системных бросков и roll.id.

`chat.test.tsx` проверяет parser и основные public сценарии; общий IPC/render стенд
находится в `chatTestSetup.tsx`. `ChatPanel.commands.test.tsx` проверяет роли,
персонажа, полный payload, pending/reject/draft; `ChatPanel.history.test.tsx` —
merge/scroll/lifetime; `ChatPanel.messages.test.tsx` — system codes RU/EN,
fallback/time/sender и отображение костей. Новые сценарии прошли на исходнике и
после переноса. `personalFeed.test.ts` и `RollStatistics.test.tsx` сохраняются.
Ручная/native приёмка в установленном приложении выполняется владельцем отдельно.
