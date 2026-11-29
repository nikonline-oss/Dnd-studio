import { useTranslation } from 'react-i18next';
import { usePluginNavigator } from './usePluginNavigator';
import { pluginMenuItems } from './pluginMenuItems';
import { InstalledPluginRow } from './InstalledPluginRow';
import { BundledPlugins } from './BundledPlugins';
import { PluginRemovalConfirm } from './PluginRemovalConfirm';
import { ErrorText } from '@/shared/ui/ErrorText';
import { IconButton } from '@/shared/ui/IconButton';
import { NavSection } from '@/shared/ui/NavSection';
import { ContextMenu } from '@/shared/ui/ContextMenu';

/**
 * Navigator: the campaign's plugins (ADR-0023). GM roles install bundled ones or a `.dndplugin`
 * file, choose the campaign's rule system and uninstall the rest. Every local plugin is shown as
 * unsigned until the catalog signs them (stage 5).
 */
export function PluginsView() {
  const { t, i18n } = useTranslation();
  const lang = i18n.resolvedLanguage ?? i18n.language;
  const navigator = usePluginNavigator();
  const {
    openPlugin,
    selectedTheme,
    isGm,
    canManage,
    plugins,
    system,
    submit,
    installBundled,
    installFile,
    installBytes,
    notInstalled,
    busy,
    dropping,
    menu,
    setMenu,
    setDeleting,
    toDelete,
    openMenu,
    commands,
    onDragOver,
    onDragLeave,
    onDrop,
  } = navigator;
  const menuItems = pluginMenuItems({ ...navigator, t, lang });

  return (
    <div
      style={{ display: 'contents' }}
      onContextMenu={(e) => {
        openMenu(e, null);
      }}
      onDragOver={onDragOver}
      onDragLeave={onDragLeave}
      onDrop={onDrop}
    >
      <NavSection
        icon="puzzle"
        title={t('plugins.title')}
        count={plugins.length}
        actions={
          canManage && (
            <IconButton
              icon="filePlus"
              label={t('plugins.installFile')}
              disabled={busy}
              onClick={() => {
                installFile.mutate();
              }}
            />
          )
        }
      >
        {dropping && <p className="nav-empty">{t('plugins.dropHint')}</p>}
        {(installBytes.error || installFile.error) && (
          <ErrorText error={installBytes.error ?? installFile.error} />
        )}
        {plugins.length === 0 && !dropping && <p className="nav-empty">{t('plugins.empty')}</p>}
        <ul className="plugin-list" aria-label={t('plugins.title')}>
          {plugins.map((plugin) => (
            <InstalledPluginRow
              key={plugin.id}
              plugin={plugin}
              system={system}
              selectedTheme={selectedTheme}
              canManage={canManage}
              busy={busy}
              openMenu={openMenu}
              openPlugin={openPlugin}
              commands={commands}
              t={t}
              lang={lang}
            />
          ))}
        </ul>
        {canManage && notInstalled.length > 0 && (
          <BundledPlugins
            notInstalled={notInstalled}
            busy={busy}
            openMenu={openMenu}
            installBundled={installBundled}
            t={t}
            lang={lang}
          />
        )}
        {isGm && !canManage && <p className="nav-empty">{t('plugins.remote')}</p>}
        <ErrorText error={installFile.error ?? installBundled.error ?? submit.error} />
        {canManage && toDelete && (
          <PluginRemovalConfirm
            toDelete={toDelete}
            busy={busy}
            setDeleting={setDeleting}
            commands={commands}
            t={t}
            lang={lang}
          />
        )}
        {menu && (
          <ContextMenu
            x={menu.x}
            y={menu.y}
            label={t('plugins.title')}
            items={menuItems}
            onClose={() => {
              setMenu(null);
            }}
          />
        )}
      </NavSection>
    </div>
  );
}
