# Редакторы триггеров

`StepEditor.tsx` управляет оболочкой одного шага: выбором действия, перемещением,
удалением и условием `when`. Он передаёт наружу полный `TriggerStep`. Черновик,
проверки Save/Run, роль и optimistic version остаются у `TriggerEditor.tsx`.

| Модуль                                               | Ответственность                                                                  |
| ---------------------------------------------------- | -------------------------------------------------------------------------------- |
| `stepActions.ts`                                     | Порядок типов действий, прежние defaults `newAction` и типизированные props форм |
| `StepActionFields.tsx`                               | Выбор формы по discriminated union действия                                      |
| `useStepOptions.ts`                                  | Audio по имени, карты и доступные зоны, включая уже выбранную вне привязки       |
| `VisibilityActionFields.tsx`                         | Reveal и видимость карточки                                                      |
| `TextActionFields.tsx`                               | Сообщение, бросок, выдача предмета и запуск боя                                  |
| `ResourceActionFields.tsx`, `AttackFields.tsx`       | Ресурс, цель, проверка попадания и ручной бросок                                 |
| `ConditionActionFields.tsx`                          | Добавление и снятие условия                                                      |
| `AudioActionFields.tsx`, `AudioFields.tsx`           | Действия sound/sting/stop и общие выбор звука/громкость                          |
| `SpawnActionFields.tsx`                              | Персонаж, количество и размещение токенов                                        |
| `EffectActionFields.tsx`, `EffectDurationFields.tsx` | Эффект, повторяющийся ресурс и четыре единицы длительности                       |
| `PluginActionFields.tsx`                             | Механика плагина, источник, цель и координаты                                    |
| `RuleFields.tsx`                                     | Общие список правил, режим урон/лечение и поле костей                            |

Общие поля возвращают значение вызывающей форме и не отправляют intents.
Форма сохраняет прочие поля действия; оболочка сохраняет `when`. Callback каждой
формы ограничен её веткой `TriggerAction` через `StepAction<T>`.

Пустой звук в stop означает `null`/все звуки; sound/sting сохраняют обязательный
asset. Условие эффекта необязательно, в отличие от add/remove_condition. Отключение
повторяющегося ресурса очищает ресурс и кости вместе. Координаты plugin_action
показываются в CSS px с преобразованием Units16; spawn сохраняет прежние числовые
координаты. Эти политики остаются в соответствующих формах.

`StepEditor.test.tsx` проверяет переключения, сохранение условия и прочих полей,
фокус, выбор зон, null-политики, длительности и числовые преобразования.
`stepTestSetup.tsx` содержит данные и контролируемую оболочку для этих сценариев.
Существующие `triggers.test.tsx`, `mapScope.test.tsx` и `RollRequests.test.tsx`
проверяют интеграцию с редактором, доской, шаблонами и игровыми командами.

## Форма триггера

`TriggerEditor.tsx` проверяет роль, наличие карточки и триггера, затем создаёт
`TriggerForm` с ключом по версии. `TriggerForm.tsx` соединяет данные, состояние,
команды и секции; обработчики секций используют общий `TriggerUpdate`.

| Модуль                                         | Ответственность                                                             |
| ---------------------------------------------- | --------------------------------------------------------------------------- |
| `useTriggerDraft.ts`                           | Initial/draft, dirty, обновление и Discard с прежним порядком сброса ошибок |
| `triggerDraftErrors.ts`, `TriggerFeedback.tsx` | Проверки заполненности и сообщения о локальных/серверных ошибках            |
| `useTriggerRun.ts`                             | Выбор токена, доступность запуска по картам и команда Run                   |
| `triggerCommands.ts`                           | Защита Save/Delete, версии и закрытие вкладки после успешного удаления      |
| `TriggerHeader.tsx`                            | Имя, enabled/once и признак исчерпанного запуска                            |
| `TriggerMapsFields.tsx`                        | Режим одной/нескольких карт, отсутствующие карты и preview                  |
| `TriggerEventFields.tsx`, `triggerEvents.ts`   | Тип события, defaults, зона, броски и имя предмета                          |
| `TriggerTokensFields.tsx`                      | Список токенов, подписи, выбор и дедупликация                               |
| `TriggerStepsFields.tsx`                       | Порядок, добавление, удаление и редактирование шагов                        |
| `TriggerFooter.tsx`, `TriggerDeleteDialog.tsx` | Save/Discard/Run и подтверждение удаления                                   |
| `triggerZones.ts`                              | Общий выбор зон для события и ресурсного шага                               |
| `triggerConditions.ts`                         | Общая nullable-нормализация condition и step.when                           |
| `triggerEditorTypes.ts`                        | Общие типы обновления черновика и mutation редактора                        |

Discard сбрасывает данные и ошибку редактирования; режим карт, выбранный токен
запуска и состояние подтверждения остаются локальными. Новая авторитетная версия
пересоздаёт всю форму. Сохранение и запуск используют отдельные mutation;
ожидание любой из них блокирует прежний общий fieldset. Диалог удаления остаётся
вне этого fieldset и закрывает вкладку только после успеха.

`TriggerEditor.draft.test.tsx` проверяет этот жизненный цикл, отказы, ожидание Save,
порядок шагов, выбор зон/токенов и сохранение выражений. Общий стенд этих проверок
и `mapScope.test.tsx` находится в `triggerEditorTestSetup.tsx`.

## Диалог шаблонов

[TemplateDialog.tsx](TemplateDialog.tsx) координирует прежнюю локализацию,
GM/board guard, Dialog, параметры, actions и ErrorText. Публичный fillTemplate
сохраняет реэкспорт из диалога.

| Модуль                                                         | Ответственность                                                         |
| -------------------------------------------------------------- | ----------------------------------------------------------------------- |
| [fillTemplate.ts](fillTemplate.ts)                             | Прежняя рекурсивная подстановка строк/чисел, неизменные keys/primitives |
| [useTriggerTemplateCreation.ts](useTriggerTemplateCreation.ts) | Прежние selectors/2 state/complete и async trigger→card создание        |
| [TriggerTemplateList.tsx](TriggerTemplateList.tsx)             | Stateless listbox/options, identity selection и values reset            |
| [TriggerTemplateActions.tsx](TriggerTemplateActions.tsx)       | Stateless incomplete status/footer/disabled/cancel                      |
| [TriggerTemplateParamField.tsx](TriggerTemplateParamField.tsx) | Прежние собственные hooks/rules, ElementField/options/number/text       |
| [triggerTemplateTypes.ts](triggerTemplateTypes.ts)             | Общий внешний контракт dialog/controller                                |

Chosen хранит DTO: сравнение ===tpl и reset values даже при повторном выборе
сохранены. Snapshot/board/role изменения не создают нового сброса. Description
использует truthy fallback: пустая строка показывает plugin, не пустой label.
ParamField сохраняет undefined-options→input и []→select с пустым option;
число хранится строкой до fillTemplate. Complete проверяет только trim, не число.

Create сохраняет прежний try/catch и последовательность: UUID trigger до fill,
create_trigger с map_ids??[], затем только после accepted новый UUID и board card
4160×2400/GM. Второй отказ не откатывает первый запрос. Captured board/position/
chosen/values/callbacks сохраняются через await; успех openTrigger→onClose.
Dialog/fields/list/cancel остаются доступными при pending как раньше; unmount
не добавляет отмены текущего async создания. Новых effects/listeners/retry нет.

[templateTestSetup.tsx](templateTestSetup.tsx) использует реальный IPC/QueryClient/
ElementPicker controlled host. 33 public сценария в
[TemplateDialog.fields.test.tsx](TemplateDialog.fields.test.tsx),
[TemplateDialog.create.test.tsx](TemplateDialog.create.test.tsx) и
[fillTemplate.regression.test.ts](fillTemplate.regression.test.ts) прошли на
исходнике и после переноса; вместе с прежними triggers/ElementPicker tests — 80.
Проверены роли/labels/description, все field kinds, identity/rules/options, packets/
UUID sequence/versions/captured props, оба rejection и cancel/in-flight behavior,
whole numeric/legacy kinds/ordered substitutions. Native приёмка остаётся владельцу.
