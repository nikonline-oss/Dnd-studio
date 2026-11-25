import { useTranslation } from 'react-i18next';

export function TriggerDeleteDialog({
  busy,
  onConfirm,
  onCancel,
}: {
  busy: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  const { t } = useTranslation();
  return (
    <div
      role="alertdialog"
      aria-label={t('triggers.delete')}
      className="confirm-bar"
      onKeyDown={(e) => {
        if (e.key === 'Escape') onCancel();
      }}
    >
      <p>
        {t('triggers.deleteEverywhere', {
          defaultValue: 'Delete this trigger and its cards from every board?',
        })}
      </p>
      <button
        type="button"
        autoFocus
        disabled={busy}
        onClick={() => {
          onConfirm();
        }}
      >
        {t('common.confirmDelete')}
      </button>
      <button
        type="button"
        onClick={() => {
          onCancel();
        }}
      >
        {t('journal.cancel')}
      </button>
    </div>
  );
}
