# Навигатор плагинов

[PluginsView.tsx](PluginsView.tsx) координирует локализацию и прежний NavSection:
installed/bundled lists, hints/errors, подтверждение удаления и контекстное меню.

| Модуль                                               | Ответственность                                                                       |
| ---------------------------------------------------- | ------------------------------------------------------------------------------------- |
| [usePluginNavigator.ts](usePluginNavigator.ts)       | Прежние selectors/query/mutations, три local state, общие команды, menu/drag handlers |
| [pluginNavigatorTypes.ts](pluginNavigatorTypes.ts)   | Menu target и общий контракт команд                                                   |
| [pluginMenuItems.ts](pluginMenuItems.ts)             | Чистая сборка элементов меню с прежним порядком, guards и Refresh                     |
| [InstalledPluginRow.tsx](InstalledPluginRow.tsx)     | Installed row, system/trust badges, palette, setSystem и ConfirmButton                |
| [BundledPlugins.tsx](BundledPlugins.tsx)             | Доступные bundled packages и install actions                                          |
| [PluginRemovalConfirm.tsx](PluginRemovalConfirm.tsx) | Отдельное context uninstall подтверждение, Escape/cancel и immediate close            |

Контроллер сохраняет порядок selectors, bundled query, четырёх mutations и трёх
state (dropping/menu/deleting). Query key `['pluginBundled']` и options прежние;
новые effects, timers и cache invalidation не вводятся. Props UI выводятся из
контроллера и существующих PluginDto/BundledPlugin, без копии DTO.

`canManage` допускает GM/co-GM локально, online и hosted reconnecting. Правило
`canEdit` у [PluginSettingsView.tsx](PluginSettingsView.tsx) отличается: hosted
reconnecting там не даёт редактировать настройки. Эти правила не объединены.
NotInstalled сравнивает id+version; busy учитывает submit и три install mutations.

SetSystem, uninstall и palette toggle переиспользуют общие callbacks. Guards и
подтверждения остаются у вызывающего UI/menu. Палитра меняет только локальные
settings; её parser и whitelist общие из shared/theme. ConfirmButton остаётся
в row с key=plugin.id, сохраняя armed state при reorder/version update.
Context confirmation отправляет uninstall и сразу закрывается, не ожидая ответа.

HTML drop сохраняет Files guard, hint/relatedTarget contains, первый подходящий
case-insensitive `.dndplugin`, исходные имя и bytes. Busy guard у drop не добавлен.
Приоритет обеих error lines и прежнее двойное отображение installFile error
сохранены. IPC acceptance/rejection/cancellation обрабатывают прежние adapters.

[pluginNavigatorTestSetup.tsx](pluginNavigatorTestSetup.tsx) — общий IPC/QueryClient
стенд, используемый исходными plugins/context tests и тремя новыми файлами:

- [PluginsView.roles.test.tsx](PluginsView.roles.test.tsx): роли/remote states,
  id/version filtering, empty view и локальная палитра.
- [PluginsView.commands.test.tsx](PluginsView.commands.test.tsx): общие intent
  envelopes, system protection, оба подтверждения, pending, errors и меню/refresh.
- [PluginsView.drag.test.tsx](PluginsView.drag.test.tsx): hint/leave, bytes/extension,
  readonly и повторный drop при pending.

35 новых публичных сценариев прошли на исходнике и после переноса; вместе с
существующими plugins/theme/selection tests — 78. Проверки DOM/cache/IPC
не подменяют ручную приёмку file dialog/drag/focus в native приложении владельцем.
Настройки правил, каталоги/подписи, backend/protocol и theme parser вне этого среза.
