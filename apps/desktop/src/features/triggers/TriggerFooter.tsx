import { useTranslation } from 'react-i18next';
import { ElementField } from '@/shared/ui/ElementPicker';
import { Icon } from '@/shared/ui/Icon';

export function TriggerFooter({
  dirty,
  busy,
  hasErrors,
  manual,
  canRun,
  runBlock,
  triggerId,
  fireToken,
  setFireToken,
  discard,
  run,
  onDelete,
}: {
  dirty: boolean;
  busy: boolean;
  hasErrors: boolean;
  manual: boolean;
  canRun: boolean;
  runBlock: string | null;
  triggerId: string;
  fireToken: string | null;
  setFireToken: (token: string | null) => void;
  discard: () => void;
  run: () => void;
  onDelete: () => void;
}) {
  const { t } = useTranslation();
  return (
    <footer className="trigger-footer">
      <button type="submit" className="btn-primary" disabled={!dirty || busy || hasErrors}>
        {t('triggers.save')}
      </button>
      <button
        type="button"
        disabled={!dirty}
        onClick={() => {
          discard();
        }}
      >
        {t('triggers.revert')}
      </button>
      {manual && (
        <span className="trigger-run">
          <ElementField
            label={t('triggers.runFor')}
            kinds={['token']}
            value={fireToken ? { kind: 'token', id: fireToken } : null}
            onChange={({ id }) => {
              setFireToken(id);
            }}
          />
          <button
            type="button"
            disabled={dirty || !canRun || busy}
            aria-describedby={runBlock ? `trigger-run-${triggerId}` : undefined}
            onClick={() => {
              run();
            }}
          >
            <Icon name="bolt" />
            {t('triggers.run')}
          </button>
          {runBlock && (
            <p id={`trigger-run-${triggerId}`} className="trigger-run-status muted" role="status">
              {t(`triggers.runBlocked.${runBlock}`)}
            </p>
          )}
        </span>
      )}
      <button
        type="button"
        disabled={busy}
        onClick={() => {
          onDelete();
        }}
      >
        {t('triggers.delete')}
      </button>
    </footer>
  );
}
