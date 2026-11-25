import { useTranslation } from 'react-i18next';
import { IntentRejected } from '@/shared/ipc/client';

export function TriggerFeedback({ errors, error }: { errors: string[]; error: unknown }) {
  const { t } = useTranslation();
  const serverField =
    error instanceof IntentRejected && error.reason.code === 'invalid' ? error.reason.field : null;
  return (
    <>
      {errors.length > 0 && (
        <ul id="trigger-errors" role="status" className="error-text">
          {errors.map((error) => (
            <li key={error}>{error}</li>
          ))}
        </ul>
      )}
      {serverField && (
        <p role="alert">
          {t('triggers.fieldRejected', {
            field: t(
              serverField === 'condition'
                ? 'triggers.condition'
                : serverField === 'steps'
                  ? 'triggers.thenTitle'
                  : serverField === 'event'
                    ? 'triggers.whenTitle'
                    : serverField === 'map_ids'
                      ? 'triggers.mapsTitle'
                      : 'triggers.name',
            ),
            defaultValue:
              'Check {{field}}: the server rejected this value. Your draft has been kept.',
          })}
        </p>
      )}
    </>
  );
}
