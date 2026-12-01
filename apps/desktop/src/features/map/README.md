# Сцена карты

## Общие запросы обновления карты

[mapUpdateRequest.ts](../../shared/game/mapUpdateRequest.ts) используется восемью
путями: четыре в `MapList.tsx`, `GridForm.tsx`, `MapDescription.tsx`, map ветка
`../boards/useBoardListController.ts` и переименование в `../boards/BoardDialogs.tsx`.
Patch выведен из существующего Intent, id/version — из MapDto; четыре nullable поля
name/description/grid/visible_to_players получают значение через `?? null`.
Пустая строка и false сохраняются. Сборщик не валидирует и не хранит состояние.

Trim/no-op/validation, guards, draft keys, captured/current version и callbacks
остаются у вызывающего кода. В частности, меню MapList сохраняет захваченную версию,
inline editor — текущую, диалог BoardDialogs — версию открытого переименования.
Public тесты этих путей проверяют полные nullable payload и различия версий;
сценарии прошли до и после замены сборки request.

## Модули сцены

`MapScene.ts` соединяет слои, контроллеры и жизненный цикл карты. Визуализация,
ресурсы, редактирование зон, перенос токенов, рисование и camera/pan выделены отдельно.
React передаёт данные через прежний API. Прицеливание, создание сцены, общий callback
bridge, выбор инструментов и команды зон хоста `MapView.tsx` выделены отдельно;
HTML drop персонажа также выделен в отдельный hook. MapView связывает данные,
сцену, команды и UI.

| Модуль                  | Ответственность                                                           |
| ----------------------- | ------------------------------------------------------------------------- |
| `sceneTypes.ts`         | Общие типы callbacks и инструментов; `MapScene` сохраняет type re-exports |
| `MapBackground.ts`      | Placeholder, загрузка тайлов, texture/bitmap и защита от поздней загрузки |
| `MapGrid.ts`            | Создание повторяемой grid texture, параметры sampling и её освобождение   |
| `MapToolPreview.ts`     | Preview прямоугольника/кисти/зоны и контур кисти                          |
| `sceneDrawing.ts`       | Общая модель drawing и shapes для preview и завершения drawing            |
| `MapMovementPreview.ts` | Линия маршрута, точки и локализованная подпись расстояния                 |
| `MapPluginOverlays.ts`  | Область, дальность и затухающие эффекты механик плагина                   |

Существующие `FogLayer`, `TokenLayer` и `ZoneLayer` сохраняют свои обязанности.
Геометрия переиспользует `viewport`, `gridPattern`, `fogShapes`, `zoneEdit`,
`tokenMath` и `movementPath`. `screenLength16` в `viewport.ts` переводит длину
из CSS px в Units16 при zoom без округления; он общий для handle hit, ручек зоны
и штрихов preview. Фиксированные толщины контуров зоны сохраняют свою политику.

Порядок world-слоёв: background → grid → tokens → fog → zones → tool preview →
movement path → movement label → plugin area → plugin range → plugin effects.
Контейнеры слоёв не добавляют промежуточные преобразования координат.

## Владение и очистка

Дерево сцены владеет display nodes новых слоёв. `MapBackground` владеет внешними
tile textures/bitmap; `MapGrid` — generated texture. Порядок `destroy` сохраняется:

1. Инвалидировать background load serial.
2. Снять stage/window/canvas/renderer listeners и удалить world из stage.
3. Вызвать прежние destroy у tokens/fog/zones.
4. Разрушить оставшееся дерево world с children.
5. Освободить внешние background textures, затем bitmap.
6. Освободить generated grid texture.

На смене фона прежние внешние ресурсы освобождаются перед удалением его display
nodes. Поздний успешный результат старой загрузки закрывает bitmap; поздняя ошибка
старой загрузки игнорируется. Cache keys остаются у координатора. Скрытая карта
сохраняет прежнюю загрузку и кеш, а следующая смена фона инвалидирует serial.

## Проверки

`MapScene.resources.test.ts` проверяет загрузки, кеш и lifetime через публичный API.
`MapScene.rendering.test.ts` проверяет параметры сетки, порядок слоёв, previews,
масштаб штрихов и fade. Общий CPU-стенд — `sceneTestSetup.ts`/`sceneTestPixi.ts`.
`MapScene.input.test.ts` использует публичные события сцены и токенов; остальные map-тесты
проверяют host API, геометрию, роли и игровые команды. Визуальная/GPU-приёмка
в установленном приложении выполняется отдельно владельцем.

## Редактирование зон

`ZoneInteraction.ts` владеет списком/выбором зон, активным grab, override и историей
нажатий на подпись. Сцена маршрутизирует события и передаёт узкий `ZoneEditSurface`:
viewport, перевод координат, labelBox, cursor и redraw. Контроллер получает прежние
`ZoneEditCallbacks`; изменение отправляется с исходным ZoneDto/version.

| Модуль                       | Ответственность                                                            |
| ---------------------------- | -------------------------------------------------------------------------- |
| `zoneInteractionGeometry.ts` | Приоритет hit test и вычисление зоны после drag через общую `zoneEdit`     |
| `zoneInteractionTypes.ts`    | Grab/drag/override, viewport/renderer контракт, общие LabelBox и HANDLE_PX |
| `sceneInput.ts`              | Общие 4 CSS px и минимальный pointer-контракт для ввода карты              |

`ZoneLayer` сохраняет совместимые экспорты LabelBox/HANDLE_PX. Приоритеты остаются:
selected handles → selected/reversed labels → selected/topmost shape. Preview
снимается при смене версии/исчезновении зоны либо прежним API отказа. Обычный drop
сравнивает shape/label и отправляет только изменённые поля один раз.

По согласованному исправлению n-3609e4228eb1 cancel/outside/blur, переключение режима,
скрытие/смена/resize карты отменяют активный grab и несохранённый preview, а также
историю двойного нажатия. Уже отправленный override ждёт ack/rejection как прежде.
Контроллер возвращает признак сброшенного preview; сцене принадлежит redraw.

`MapScene.zones.test.ts` проверяет public input, пороги и версии;
`MapScene.zoneCancel.regression.test.ts` — отмену, sent override и историю нажатий.
Стенд этих сценариев находится в `zoneTestSetup.ts`. Воспроизведение исходных семи
сбоев записано до переноса состояния; оно отделено от проверок сохранённого поведения.

## Перенос токенов

`TokenInteraction.ts` владеет текущими TokenView, захватом токена (смещение, начальная
точка и порог движения), режимом combat и id токена маршрута. `tokenInteractionTypes.ts`
описывает минимальный pointer и `TokenSurface`: текущие map/grid/zoom, перевод координат,
доступность захвата и cursor. Карта/камера/инструмент остаются у сцены; контроллер читает
их актуальные значения через адаптер. Второго списка или drag state в сцене нет.

`TokenLayer` владеет sprites, временной позицией во время drag и `Landings`: обычный drop
сохраняет локальную позицию до подтверждения или прежнего timeout 3000мс. `MapMovementPreview`
рисует маршрут и подпись. Дерево сцены продолжает владеть display nodes и их освобождением;
контроллер не добавляет Pixi-ресурсов и не зависит от Pixi.

Обычное движение отправляет одну final-команду на release: Alt пропускает snap, после
него идут clamp и Units16. Combat оставляет sprite на месте и показывает маршрут; на
release вычисляет его конец из актуального snapshot и отправляет только изменившуюся
позицию. Общие вычисления остаются в `tokenMath`/`movementPath`, порог 4 CSS px — в
`sceneInput.ts`. Различающиеся правила обычного и боевого движения сохранены.

`MapScene.input.test.ts` сохраняет прежние 12 сценариев через общий CPU-стенд без
доступа к private полям. `MapScene.tokens.test.ts` проверяет границу порога, grab offset,
Alt/snap/clamp, square/hex/no-grid маршруты, no-op/актуальный snapshot, landing/ack/timeout
и отмену при lifecycle/потере прав. Общий fixture находится в `tokenTestSetup.ts`.
Эти сценарии прошли до и после переноса. Escape приходит через прежний `cancelMovement`;
новые правила отмены и протокол этот этап не вводит.

## Рисование тумана и новых зон

`FogInteraction.ts` владеет FogTool и Drawing: начало, накопление точек, завершение,
отмена и hover кисти. Его `DrawingSurface` читает текущие map size/zoom и переводит
pointer в map units. Адаптеры fog/token/zone используют общий перевод координат
в сцене; Units16-преобразование зоны остаётся явным. `MapScene` сохраняет порядок
маршрутизации и последующую обработку pan после завершения рисунка.

Preview и отправка фигур используют прежние `Drawing`/`drawingShapes`; clamp,
округление, допустимый радиус, отбор точек и chunks кисти остаются в `fogShapes`.
Контроллер сохраняет последнюю точку move: release не добавляет новый образец.
Перед callback preview очищается, но завершённый Drawing остаётся локальным снимком.
Brush click отправляет одну точку; пустой rect ничего не отправляет; зона идёт
через отдельный onZone. Порядок brush shapes сохраняется.

`MapToolPreview` рисует, `FogLayer` владеет маской; display nodes и их lifetime
сохраняет сцена. Контроллер не создаёт Pixi-ресурсы. Публичные методы/callbacks,
правила кнопок, отмены и host отправка intents остаются прежними.

`MapScene.drawing.test.ts` проверяет public input через `fogTestSetup.ts`: фигуры,
clamp/Units16, brush sampling/радиус/chunks, hover/zoom, cancel/lifecycle, middle pan
и порядок callback. Новые сценарии прошли на исходной сцене и после переноса.
Реальная GPU-приёмка кисти, тумана и создания зон выполняется отдельно владельцем.

## Камера и pan

`MapCamera.ts` владеет Camera, pendingFit и началом pan/click. `CameraSurface` читает
актуальные map/screen размеры и передаёт transform, cursor и пустой click сцене.
`MapScene` хранит текущую карту/cache keys, применяет world.position/scale и после
смены камеры перерисовывает выбранные zone handles. В сцене нет второй Camera
или копии начала pan. Контроллер не владеет listeners/Application/Pixi-ресурсами.

Вычисления остаются в `viewport.ts`: fit/clamp/pan/wheel/zoom, ограничения масштаба
и видимой части карты. Fit при нулевой ширине или высоте canvas откладывается;
resize выполняет ожидающий fit либо clamp текущей камеры. Wheel сначала отменяет
прокрутку страницы и сохраняет привязку к canvas offsets с прежним deltaMode.

Pan использует CSS дельты. Left click на пустой карте снимает выбор при расстоянии
от press до release строго меньше 4 px, middle этого не делает. Порядок сброса
pan state/cursor/select сохранён; onCancel очищает pan после остальных контроллеров.
Общие `ScenePointer`/`ScenePress` используются камерой и токенами, `CLICK_SLOP_PX`
остаётся общим, а установка cursor переиспользуется адаптерами сцены.

`MapScene.camera.test.ts` через `cameraTestSetup.ts` проверяет fit/resize/отложенный
fit, wheel anchor/deltaMode/limits, round-trip координат, pan/buttons/click/cancel
и взаимодействие с fog/combat/zone handles. Эти сценарии прошли до и после переноса.
Существующие viewport/controller/resource тесты сохраняются. Реальная GPU-приёмка
zoom/pan/resize выполняется отдельно владельцем.

## Прицеливание действий в MapView

`useMapActionAim.ts` связывает map-scoped ActionAim, доступные действия, plugin
overlays, таймер эффектов и подтверждение команды. Zustand остаётся единственным
владельцем ActionAim. Hook получает прежний submit от MapView: pending/error общие
для действий, тумана и остальных команд хоста; второй mutation не создаётся.

| Модуль                 | Ответственность                                                  |
| ---------------------- | ---------------------------------------------------------------- |
| `mapActionLookup.ts`   | Общие lookup по rules_view и варианты действий выбранного токена |
| `mapActionPoint.ts`    | Первый hit, distance metric, scale tolerance и валидность цели   |
| `MapActionButtons.tsx` | Выбор действия, enabled/reason и локализованные labels           |
| `MapActionConfirm.tsx` | Подтверждение, retarget/cancel и прежние guards/pending          |

Выбранный токен и источник начатого действия могут различаться. Lookup принимает
явные token/action id и только RulesView; defaults остаются у вызова. Range overlay
использует найденный source?.id, статус/confirm — aim.source. Отсутствующая дальность
остаётся undefined для геометрии и получает 0 для отображения. Static feature/reaction
filter и sheet actions сохраняют разные правила; CharacterActions/beginActionAim
с их открытием вкладки и self-point остаются прежними.

Четыре plugin effects сохраняют порядок и dependencies. Fade рисуется сразу и каждые
50мс, затем останавливается; settings/map/unmount выполняют прежний cleanup. Canvas
capture, hover→lock, coords/Units16 и preview перед вычислением цели сохранены.
Подтверждение отправляет прежний execute_plugin_action, success очищает aim/area.
MapScene/PixiHost lifecycle, callback refs и остальные MapView команды не меняются.

Общий host-стенд `mapViewTestSetup.tsx` используется прежними MapView-тестами и
новыми группами. `mapActionTestSetup.tsx` содержит типизированные данные действий.
`MapView.actions.test.tsx` проверяет роли/flags/targets/range/команды/pending/error;
`MapView.actionEffects.test.tsx` — таймеры, настройки, cleanup и разные lookup keys.
Новые сценарии прошли на исходном MapView и после переноса; реальная GPU-приёмка
прицеливания остаётся отдельной проверкой владельца.

## Создание сцены и актуальные callbacks

`mapSceneHost.ts` обрабатывает ready/error события PixiHost: создаёт MapScene только
на ready, передаёт прежние callbacks, сообщает image/renderer failure и возвращает
cleanup. Cleanup сначала вызывает setScene(null), затем destroy сцены. PixiHost
сохраняет владение Application, async init и ресурсами; scene/failure state остаются
в MapView. Типы callbacks берутся из существующего конструктора MapScene.

`useSceneCallbackRef.ts` заменяет пять повторяющихся ref/effect пар: zoneEdits,
sendZone, sendMove, tokenClick и sendFog. Ref стабилен в течение mount; начальное
значение — прежний noop или объект noops. Текущий callback записывается только в
passive effect после commit и обновляется на каждом render. Относительный порядок
эффектов сохранён, ref.current во время render не меняется.

Сцена читает ref.current при событии и получает актуальные snapshot/map данные.
Тела команд, общий submit, version/null/UUID поля и начальный map-контекст целого
fog batch сохраняются. Ошибка останавливает оставшиеся shapes батча; следующий
callback может отправить новый. Отложенное переименование сохраняет setTimeout(0).

`MapView.host.test.tsx` проверяет public host/renderer callbacks: обычный и StrictMode
mount/cleanup, поздний ready, начальные noops, свежий snapshot/selection, LWW, очередь
fog shapes, map/error контекст, zone rollback/rename и logging/failure. Общий стенд
`mapViewTestSetup.tsx` поддерживает delayed ready и StrictMode на корне render.
Эти сценарии прошли до и после переноса; native/GPU-приёмка остаётся владельцу.

## Инструменты и команды зон в MapView

`useMapToolState.ts` хранит выбранный fog tool и читает общий `useZoneTool`: создание
или redraw/add временно включает zone, затем edit mode — zone_edit. Выбор zone_edit
не перезаписывает сохранённый fog tool. Выбор/режимы зон остаются в Zustand.

`useMapZoneCommands.ts` владеет переименованием и прежними committed callbacks
zoneEdits/sendZone. Hook расположен после combat effect; порядок обновления сцены,
сброс выбора при смене карты и начальные noops сохранены. Команды используют общий
submit хоста: edit отправляет исходную версию grab, rename — актуальную версию зоны.
Отказ edit снимает override; replace/add сбрасывает drawing сразу после отправки,
до ack. Составные формы переиспользуют прежний `zoneParts`.

`zoneUpdateRequest.ts` объединяет только envelope update_zone/id/expectedVersion
для трёх команд хоста и двух переименований ZoneList. Patch выведен из общего Intent;
trim, null и пропущенные поля остаются политикой вызывающего кода. Другие команды
ZoneList, UUID/map/count новых зон и протокол не меняются.

`MapZoneRename.tsx` содержит прежний uncontrolled input без отдельного state/key:
focus/select, Enter/Escape через blur, maxLength и позиция сохранены. Dirty input
переживает обновление snapshot, а отправка использует актуальную зону.

`MapView.zones.test.tsx` проверяет роли, приоритет инструментов, rename/blur/версию,
смену карты, исходную версию edit, nullable поля, rollback, создание и replace/add
до ack, а также оба переименования ZoneList. Новые сценарии прошли на исходном коде
и после переноса. Визуальная приёмка инструментов и зон остаётся владельцу.

## Перенос персонажа и создание токена

`useMapCharacterDrop.ts` владеет canDrop/dropping и HTML drag handlers. Он получает
текущие isGm/map/scene/snapshot и общий submit от MapView; дополнительных query,
mutation, подписок и effects нет. От сцены нужен только canvasToMap, от snapshot —
characters. Root сохраняет прежние handlers, data-dropping и hint.

Drop разрешён GM/CoGM при наличии карты/готовой сцены и CHARACTER_DRAG_TYPE. DragOver
ставит copy и показывает hint; переход к дочернему элементу его не снимает. Drop
сначала скрывает hint, затем проверяет accepts и ищет персонажа в свежем snapshot.
Смена карты не добавляет нового сброса dropping.

Координаты: clientX/Y минус root bounding rect → canvasToMap → проверка finite и
включительных границ карты → Alt либо square snap → clamp/Units16. Общие вычисления
остаются в tokenMath; правила movement/combat не меняются.

Общий [createTokenRequest.ts](../../shared/game/createTokenRequest.ts) собирает
совпадающие поля создания токена для drop, TokenList и CompendiumCharacter. Вход
выведен из Intent; вызывающий код задаёт id/map_id/character_id/name/x/y. Общие
asset_id null, rotation 0, scale 1, layer tokens, visible true и disposition neutral
описаны один раз. Сборщик не генерирует UUID и не добавляет expectedVersion.

У каждого вызова сохраняются правила имени и позиции: drop использует snap, список
и компендий — прежний центр width*8/height*8. UUID создаётся в прежнем месте;
compendium onSuccess открывает карту, выбирает тот же token id и закрывает диалог.
Отказ сохраняет созданного персонажа и диалог без смены выбора.

`MapView.drop.test.tsx` проверяет public drag events, роли/MIME/готовность, offsets,
Alt/grid/clamp/границы, актуальные данные, hint и pending drops. Общий host-стенд
переиспользуется без изменений. `listContextMenus.test.tsx` и
`../compendium/characterTemplate.test.tsx` проверяют общие defaults и разные
create пути/успех/отказ. Новые сценарии прошли до и после переноса; реальная
native/GPU-приёмка остаётся владельцу.

## Список зон

[ZoneList.tsx](ZoneList.tsx) координирует локализацию, GM guard и прежний список,
empty/error, drawing/merge controls и UI `useListCommands`.

| Модуль                                               | Ответственность                                                      |
| ---------------------------------------------------- | -------------------------------------------------------------------- |
| [useZoneListController.ts](useZoneListController.ts) | Прежние hooks/selectors, Map цветовых refs и общие callbacks команд  |
| [zoneListMenuItems.ts](zoneListMenuItems.ts)         | Чистая сборка background/row menus с прежним порядком и guards       |
| [ZoneRow.tsx](ZoneRow.tsx)                           | Поля/действия строки, InlineEdit, ConfirmDelete и color ref callback |
| [ZoneDrawingNotice.tsx](ZoneDrawingNotice.tsx)       | Notice replace/add и прежний cancel drawing                          |
| [ZoneMergeControls.tsx](ZoneMergeControls.tsx)       | Кнопка merge с прежним pending disable и hint                        |

Порядок submit/useListCommands/campaign/ref/snapshot/tool hooks сохранён. При смене
mapId/role новых reset/effects нет. Ticked фильтруются по текущим зонам, сохраняя
порядок; первый становится target, остальные from. Merge передаёт target.version
и clearTicks только через onSuccess. Context menu не учитывает pending в disabled,
а merge button учитывает; это различие сохраняется.

Одинаковые create/edit/rename/redraw/add/delete/merge команды переиспользуются из
контроллера. Callers передают захваченные ZoneDto/from, без нового чтения snapshot
при submit. InlineEdit использует свежую версию строки, а открытые context
menu/form сохраняют исходную; trim/no-op остаются разными у двух shared UI.
Rename использует прежний zoneUpdateRequest с name/shape:null без label.

Key=zone.id сохраняет InlineEdit и ConfirmDelete при reorder/version update.
Color menu в момент выбора читает актуальный input из Map ref; ref callback
по-прежнему set/delete при mount/unmount. Default color/zero/hex/parseInt и версии
сохранены. Occlusion defaults обоих каналов — false; меняется только один канал.
Color/occlusion inputs disabled при pending, tick/inline/row actions — как раньше.

[zoneListTestSetup.tsx](zoneListTestSetup.tsx) — общий IPC/QueryClient стенд для
[ZoneList.tools.test.tsx](ZoneList.tools.test.tsx),
[ZoneList.commands.test.tsx](ZoneList.commands.test.tsx) и
[ZoneList.fields.test.tsx](ZoneList.fields.test.tsx). 39 новых публичных сценариев
прошли на исходнике; после переноса вместе с существующими MapView/zone/list
проверками — 135. Проверяются tool transitions, captured/current versions,
menu/row confirmation, refs после unmount/remount, merge success/rejection и
pending различия. Геометрия, Zustand store, MapView, shared UI, протокол и i18n
этим срезом не меняются; native приёмку выполняет владелец.

## Список карт

[MapList.tsx](MapList.tsx) координирует локализацию, NavSection/VirtualList,
empty/error и UI `useListCommands`. Команды и представления разделены по роли:

| Модуль                                             | Ответственность                                                                   |
| -------------------------------------------------- | --------------------------------------------------------------------------------- |
| [useMapListController.ts](useMapListController.ts) | Прежние hooks, import mutation, create и общие rename/visibility/delete callbacks |
| [mapListMenuItems.ts](mapListMenuItems.ts)         | Чистые background/row menus с прежним порядком, guards и захваченными DTO         |
| [MapListToolbar.tsx](MapListToolbar.tsx)           | Import/add buttons с разными pending-ограничениями                                |
| [MapListRow.tsx](MapListRow.tsx)                   | Строка, InlineEdit, visibility и ConfirmDelete без нового DOM wrapper             |

Порядок hooks и options мутаций сохранён. GM/CoGM могут менять карты; `remote ===
null` ограничивает только импорт. Import и submit независимы: import button
зависит только от import pending, add — только от submit pending. Menu и действия
строки дополнительных busy guards не получают. Ошибка импорта имеет прежний
приоритет над submit error.

Import открывает возвращённую карту и затем показывает toast только при downscale;
отмена (`null`) ничего не делает. Create генерирует UUID при вызове, использует
текущий count для имени, прежние 4000×3000/square70 defaults и открывает карту
только после успешного submit. Оба пути обновляют данные через прежние IPC/events.

Общие callbacks получают MapDto от callers. Открытые context menu/form сохраняют
исходную версию, inline/checkbox используют актуальную строку. Checkbox передаёт
`e.target.checked`, menu инвертирует захваченное значение; оба используют прежний
[mapUpdateRequest.ts](../../shared/game/mapUpdateRequest.ts). Различия trim/no-op
у shared InlineEdit и rename form сохранены. Key=map.id удерживает состояние
InlineEdit/ConfirmDelete при reorder/version update; VirtualList и eye label
stopPropagation остаются прежними.

[mapListTestSetup.tsx](mapListTestSetup.tsx) переиспользует исходный IPC/QueryClient
стенд из [MapList.test.tsx](MapList.test.tsx). Новые
[навигационные](MapList.navigation.test.tsx), [командные](MapList.commands.test.tsx)
и [import](MapList.import.test.tsx) сценарии проверяют роли/local/remote, pending,
create/import success/error/null, packets/versions, captured/current DTO, reorder,
реальную прокрутку VirtualList, icons и независимость мутаций. 25 новых сценариев
прошли на исходном коде и после переноса; вместе с существующими проверками — 63.
Визуальную и native-приёмку выполняет владелец.
