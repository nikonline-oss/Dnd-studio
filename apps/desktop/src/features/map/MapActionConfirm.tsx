import { useTranslation } from 'react-i18next';
import { labelText } from '@/shared/i18n/label';
import type { ActionAim } from '@/shared/state/actionAim';

interface Props {
  aim: ActionAim;
  range: number;
  enabled: boolean;
  pending: boolean;
  onRetarget: () => void;
  onConfirm: () => void;
  onCancel: () => void;
}

export function MapActionConfirm({
  aim,
  range,
  enabled,
  pending,
  onRetarget,
  onConfirm,
  onCancel,
}: Props) {
  const { t, i18n } = useTranslation();
  return (
    <div className="plugin-action-confirm" role="status">
      <strong>{labelText(aim.action.label, i18n.language)}</strong>
      <p>
        {t(aim.point ? 'actions.targetLocked' : 'plugins.chooseTarget')} ·{' '}
        {t('actions.range', { range })}
      </p>
      {aim.point && !aim.action.target_self && (
        <button type="button" disabled={pending} onClick={onRetarget}>
          {t('actions.retarget')}
        </button>
      )}
      {aim.point?.valid === false && <p role="alert">{t('actions.outOfRange')}</p>}
      <button
        type="button"
        disabled={
          !aim.point ||
          aim.point.valid === false ||
          !enabled ||
          (!aim.action.radius_cells && !aim.point.target) ||
          pending
        }
        onClick={onConfirm}
      >
        {t('plugins.applyAction')}
      </button>
      <button type="button" onClick={onCancel}>
        {t('common.cancel', { defaultValue: 'Cancel' })}
      </button>
    </div>
  );
}
