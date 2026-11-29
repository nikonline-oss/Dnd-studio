import type { TFunction } from 'i18next';
import type { PluginNavigator } from './usePluginNavigator';
import { labelText } from '@/shared/i18n/label';

type Props = Pick<PluginNavigator, 'notInstalled' | 'busy' | 'openMenu' | 'installBundled'> & {
  t: TFunction;
  lang: string;
};

export function BundledPlugins({ notInstalled, busy, openMenu, installBundled, t, lang }: Props) {
  return (
    <section className="plugin-bundled" aria-label={t('plugins.bundled')}>
      <h3>{t('plugins.bundled')}</h3>
      <ul className="plugin-list">
        {notInstalled.map((b) => (
          <li
            key={b.id}
            className="plugin-row"
            onContextMenu={(e) => {
              openMenu(e, b.id, true);
            }}
          >
            <div className="plugin-name">
              <strong>{labelText(b.name, lang)}</strong>
              <span className="muted">
                {b.version} · {t(`plugins.kinds.${b.kind}`)}
              </span>
            </div>
            <button
              type="button"
              disabled={busy}
              onClick={() => {
                installBundled.mutate(b.id);
              }}
            >
              {t('plugins.install')}
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
