import type { TFunction } from 'i18next';
import type { ZoneListController } from './useZoneListController';

type Props = Pick<ZoneListController, 'target' | 'from' | 'submit' | 'actions'> & { t: TFunction };

export function ZoneMergeControls({ target, from, submit, actions, t }: Props) {
  return (
    <div className="inline actions">
      <button
        type="button"
        disabled={!target || from.length === 0 || submit.isPending}
        onClick={() => {
          if (!target) return;
          actions.merge(target, from);
        }}
      >
        {t('zones.merge', { name: target?.name ?? '' })}
      </button>
      <span className="muted">{t('zones.mergeHint')}</span>
    </div>
  );
}
