import { useTranslation } from 'react-i18next';
import { useSubmitIntent } from '@/shared/game/useGame';
import type { CombatDto } from '@/shared/ipc/client';
import { ErrorText } from '@/shared/ui/ErrorText';

export function NextTurnButton({ combat, disabled }: { combat: CombatDto; disabled: boolean }) {
  const { t } = useTranslation();
  const submit = useSubmitIntent();
  const label = combat.turn === null ? t('initiative.firstTurn') : t('initiative.nextTurn');
  return (
    <>
      <button
        type="button"
        className="btn-primary with-text"
        disabled={disabled || submit.isPending}
        onClick={() => {
          // The combat version stops a double click from skipping a turn.
          submit.mutate({
            intent: { kind: 'next_turn', combat_id: combat.id },
            expectedVersion: combat.version,
          });
        }}
      >
        {label}
      </button>
      <ErrorText error={submit.error} />
    </>
  );
}
