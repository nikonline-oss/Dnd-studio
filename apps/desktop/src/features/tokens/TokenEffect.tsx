import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useSubmitIntent, useSnapshotSelect } from '@/shared/game/useGame';
import { labelText } from '@/shared/i18n/label';
import type { ConditionDef, TokenEffectDto } from '@/shared/ipc/client';
import { IconButton } from '@/shared/ui/IconButton';

/** One effect: its condition, time left and separately pending GM removal. */
export function TokenEffect({
  effect,
  conditions,
  isGm,
}: {
  effect: TokenEffectDto;
  conditions: ConditionDef[];
  isGm: boolean;
}) {
  const { t, i18n } = useTranslation();
  const submit = useSubmitIntent();
  const now = useNow();
  const clock = useSnapshotSelect((s) => s.campaign.game_clock?.seconds ?? 0) ?? 0;
  const lang = i18n.resolvedLanguage ?? i18n.language;
  const duration = effect.duration;
  const left =
    duration.type === 'rounds'
      ? t('effects.roundsLeft', { count: duration.remaining })
      : duration.type === 'turns'
        ? t('effects.turnsLeft', { count: duration.remaining })
        : duration.type === 'game_time'
          ? t('effects.gameSecondsLeft', { count: Math.max(0, duration.until - clock) })
          : duration.type === 'turn_end'
            ? t('effects.untilTurnEnd')
            : now === null
              ? null
              : t('effects.minutesLeft', {
                  count: Math.max(0, Math.ceil((duration.until_ts - now) / 60_000)),
                });
  const condition = effect.condition
    ? labelText(conditions.find((c) => c.id === effect.condition)?.label ?? effect.condition, lang)
    : null;

  return (
    <li className="token-effect">
      <span className="token-effect-label">{effect.label}</span>
      {condition && <span className="condition-chip">{condition}</span>}
      {left && <span className="muted">{left}</span>}
      {isGm && (
        <IconButton
          icon="trash"
          label={t('effects.remove')}
          disabled={submit.isPending}
          onClick={() => {
            submit.mutate({
              intent: { kind: 'remove_token_effect', id: effect.id },
              expectedVersion: effect.version,
            });
          }}
        />
      )}
    </li>
  );
}

/** Current time, refreshed twice a minute; null until the first passive-effect tick. */
function useNow(): number | null {
  const [now, setNow] = useState<number | null>(null);
  useEffect(() => {
    const tick = () => {
      setNow(Date.now());
    };
    tick();
    const timer = setInterval(tick, 30_000);
    return () => {
      clearInterval(timer);
    };
  }, []);
  return now;
}
