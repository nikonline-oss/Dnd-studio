import type { TFunction } from 'i18next';
import type { PluginDto } from '@/shared/ipc/client';
import type { PluginNavigator } from './usePluginNavigator';
import { pluginPalette } from '@/shared/theme/CampaignThemeSync';
import { labelText } from '@/shared/i18n/label';
import { ConfirmButton } from '@/shared/ui/IconButton';

type Props = Pick<
  PluginNavigator,
  'system' | 'selectedTheme' | 'canManage' | 'busy' | 'openMenu' | 'openPlugin' | 'commands'
> & { plugin: PluginDto; t: TFunction; lang: string };

export function InstalledPluginRow({
  plugin,
  system,
  selectedTheme,
  canManage,
  busy,
  openMenu,
  openPlugin,
  commands,
  t,
  lang,
}: Props) {
  const isSystem = plugin.id === system;
  return (
    <li
      className="plugin-row"
      aria-current={isSystem}
      onContextMenu={(e) => {
        openMenu(e, plugin.id);
      }}
    >
      <div className="plugin-name">
        <button
          type="button"
          className="plugin-open"
          onClick={() => {
            openPlugin(plugin.id);
          }}
        >
          {labelText(plugin.name, lang)}
        </button>
        <span className="muted">
          {plugin.version} · {t(`plugins.kinds.${plugin.kind}`)} · {t('plugins.license')}{' '}
          {plugin.license}
        </span>
        <span className="plugin-badges">
          {isSystem && <span className="badge">{t('plugins.system')}</span>}
          <span className="badge" data-trust="unsigned" title={t('plugins.unsignedHint')}>
            {t('plugins.unsigned')}
          </span>
        </span>
      </div>
      {pluginPalette(plugin) && (
        <button
          type="button"
          aria-pressed={selectedTheme === plugin.id}
          onClick={() => {
            commands.togglePalette(plugin.id);
          }}
        >
          {t(selectedTheme === plugin.id ? 'theme.resetPalette' : 'theme.usePalette', {
            defaultValue:
              selectedTheme === plugin.id ? 'Use default palette' : 'Use palette on this device',
          })}
        </button>
      )}
      {canManage && (
        <span className="row-actions">
          {plugin.kind === 'system' && !isSystem && (
            <button
              type="button"
              disabled={busy}
              onClick={() => {
                commands.setSystem(plugin.id);
              }}
            >
              {t('plugins.makeSystem')}
            </button>
          )}
          {!isSystem && (
            <ConfirmButton
              icon="trash"
              label={t('plugins.uninstall')}
              confirmLabel={t('common.confirmDelete')}
              disabled={busy}
              onConfirm={() => {
                commands.uninstall(plugin.id);
              }}
            />
          )}
        </span>
      )}
    </li>
  );
}
