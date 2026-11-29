import type { TFunction } from 'i18next';
import type { PluginNavigator } from './usePluginNavigator';
import { pluginPalette } from '@/shared/theme/CampaignThemeSync';
import { labelText } from '@/shared/i18n/label';
import type { MenuItem } from '@/shared/ui/Menu';

type Props = Pick<
  PluginNavigator,
  | 'plugins'
  | 'system'
  | 'selectedTheme'
  | 'canManage'
  | 'busy'
  | 'notInstalled'
  | 'menu'
  | 'commands'
  | 'installBundled'
  | 'installFile'
  | 'bundled'
  | 'setDeleting'
> & { t: TFunction; lang: string };

/** Builds actions from this render's values; guards and ordering match the navigator UI. */
export function pluginMenuItems({
  plugins,
  system,
  selectedTheme,
  canManage,
  busy,
  notInstalled,
  menu,
  commands,
  installBundled,
  installFile,
  bundled,
  setDeleting,
  t,
  lang,
}: Props) {
  const menuItems: (MenuItem | 'separator')[] = [];
  const target = plugins.find((p) => p.id === menu?.id);
  if (target && pluginPalette(target))
    menuItems.push({
      label: t(selectedTheme === target.id ? 'theme.resetPalette' : 'theme.usePalette', {
        defaultValue:
          selectedTheme === target.id ? 'Use default palette' : 'Use palette on this device',
      }),
      onSelect: () => {
        commands.togglePalette(target.id);
      },
    });
  if (canManage) {
    if (menu?.bundled && notInstalled.some((p) => p.id === menu.id)) {
      menuItems.push({
        label: t('plugins.install'),
        disabled: busy,
        onSelect: () => {
          if (menu.id && !busy) installBundled.mutate(menu.id);
        },
      });
    } else if (target) {
      if (target.kind === 'system')
        menuItems.push({
          label: t('plugins.makeSystem'),
          disabled: busy || target.id === system,
          onSelect: () => {
            if (!busy) commands.setSystem(target.id);
          },
        });
      menuItems.push({
        label: t('plugins.uninstall'),
        disabled: busy || target.id === system,
        onSelect: () => {
          setDeleting(target.id);
        },
      });
    }
    menuItems.push({
      label: t('plugins.installFile'),
      disabled: busy,
      onSelect: () => {
        if (!busy) installFile.mutate();
      },
    });
    for (const plugin of notInstalled) {
      if (menu?.bundled && menu.id === plugin.id) continue;
      menuItems.push({
        label: `${t('plugins.install')}: ${labelText(plugin.name, lang)}`,
        disabled: busy,
        onSelect: () => {
          if (!busy) installBundled.mutate(plugin.id);
        },
      });
    }
  }
  menuItems.push({
    label: t('context.refresh', { defaultValue: 'Refresh' }),
    disabled: busy || bundled.isFetching,
    onSelect: () => {
      void bundled.refetch();
    },
  });

  return menuItems;
}
