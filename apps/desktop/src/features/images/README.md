# Просмотр медиапапки

`MediaFolderView.tsx` соединяет прежние campaign/assets/folders/playlists и selection
подписки, один submit, меню и UI. Изображения и аудио используют общий просмотр папки;
состояние игровых данных остаётся в snapshot, выбранного медиа — в useSelection.

| Модуль                      | Ответственность                                          |
| --------------------------- | -------------------------------------------------------- |
| `mediaFolderTypes.ts`       | Общие edit/target, context и openMedia контракты         |
| `mediaFolderData.ts`        | Фильтрация, сортировка, descendants и folder path        |
| `useMediaFolderCommands.ts` | Edit/name/destination, begin/reset и versioned save      |
| `useMediaFolderMenu.ts`     | Menu state, context event и построение пунктов меню      |
| `MediaFolderFiles.tsx`      | Шапка, навигация и список папок/плейлистов/файлов        |
| `MediaFolderPreview.tsx`    | Выбранный плейлист, session player или изображение/тайлы |
| `MediaCommandForm.tsx`      | Управляемые поля, перемещение и подтверждение удаления   |

Menu и command hooks сохраняют четыре исходных state и их порядок. Дополнительных
query/mutation/effects нет. Меню сохраняет coordinates, preventDefault/stopPropagation,
порядок пунктов/разделителей и GM/CoGM vs Player/Spectator guards. Begin сбрасывает
ошибку submit и заполняет draft; смена folder/library или snapshot не добавляет reset.
Save/Escape/Cancel/pending, required/maxLength, focus и DOM остаются прежними.

Общий [mediaRenameRequest.ts](../../shared/game/mediaRenameRequest.ts) определяет
MediaTarget на существующих AssetDto/LibraryFolderDto/PlaylistDto и собирает
rename_asset, rename_library_folder или update_playlist с исходными tracks/version.
Он используется двумя ветками folder save и тремя ветками навигатора
[useLibraryCommands.ts](../library/useLibraryCommands.ts). Trim/no-op/permissions,
выбор target и callbacks остаются у вызовов: folder view сохраняет DTO при открытии
формы, навигатор на завершении читает свежую модель. Изменения проходят через intents.
Create/move/delete и playlist-from-folder сохраняют прежние поля, UUID, порядок
files и omitted expectedVersion для create; edit закрывается только после success.

Data helpers сохраняют localeCompare файлов/плейлистов, исходный порядок children
и destinations, null/undefined folder_id и fallback имени по первым 12 символам хеша.
Descendants включает исходную папку; path использует seen guard и останавливается
на пропавшем parent. Эти правила отличаются от навигатора с numeric collator,
dangling-parent normalization и иным playlist nesting; его модель не подменяет просмотр.
Подсчёт вложенных файлов и исключение descendants при перемещении сохранены.

Preview сохраняет keys PlaylistView/SessionAudioPlayer: обновление того же id удерживает
локальное состояние, выбор другого id создаёт новый экземпляр. Tile geometry,
display/thumbnail fallback и selection keys прежние. PlaylistView, SessionAudioPlayer
и playback lifecycles остаются без изменений.

`mediaFolderTestSetup.tsx` объединяет повторявшийся IPC/query/asset-URL стенд и fixtures
для image/context/playlist сценариев. `MediaFolderView.state.test.tsx` проверяет captured
target/version, draft/reset/error/pending/cancel и menu target; `MediaFolderView.data.test.tsx`
— порядок, роли, selection/navigation, preview/player keys, paths/descendants.
Существующие image/playlist и library проверки сохранены; новые сценарии прошли
на исходном коде и после переноса. Реальная native/media-приёмка остаётся владельцу.
