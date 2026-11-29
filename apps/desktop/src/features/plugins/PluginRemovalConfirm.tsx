import type { TFunction } from 'i18next';
import type { PluginDto } from '@/shared/ipc/client';
import type { PluginNavigator } from './usePluginNavigator';
import { labelText } from '@/shared/i18n/label';

type Props = Pick<PluginNavigator, 'busy' | 'setDeleting' | 'commands'> & {
  toDelete: PluginDto;
  t: TFunction;
  lang: string;
};

export function PluginRemovalConfirm({ toDelete, busy, setDeleting, commands, t, lang }: Props) {
  return (
    <div
      role="alertdialog"
      aria-label={t('plugins.uninstall')}
      className="confirm-bar"
      onKeyDown={(e) => {
        if (e.key === 'Escape') setDeleting(null);
      }}
    >
      <p>
        {t('plugins.uninstall')}: {labelText(toDelete.name, lang)}
      </p>
      <button
        type="button"
        className="confirm-delete"
        autoFocus
        disabled={busy}
        onClick={() => {
          if (busy) return;
          commands.uninstall(toDelete.id);
          setDeleting(null);
        }}
      >
        {t('common.confirmDelete')}
      </button>
      <button
        type="button"
        onClick={() => {
          setDeleting(null);
        }}
      >
        {t('journal.cancel')}
      </button>
    </div>
  );
}
