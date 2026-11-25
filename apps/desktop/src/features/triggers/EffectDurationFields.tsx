import { useTranslation } from 'react-i18next';
import type { ActionFieldsProps } from './stepActions';

export function EffectDurationFields({ action, onChange: set }: ActionFieldsProps<'apply_effect'>) {
  const { t } = useTranslation();
  return (
    <>
      <label className="trigger-field">
        <span>{t('effects.duration')}</span>
        <select
          value={action.duration.type}
          onChange={(e) => {
            const type = e.target.value;
            set({
              ...action,
              duration:
                type === 'rounds'
                  ? { type, rounds: 3 }
                  : type === 'turns'
                    ? { type, turns: 3 }
                    : type === 'game_time'
                      ? { type, seconds: 600 }
                      : { type: 'real_time', minutes: 60 },
            });
          }}
        >
          <option value="rounds">{t('effects.rounds')}</option>
          <option value="turns">{t('effects.turns')}</option>
          <option value="game_time">{t('effects.gameTime')}</option>
          <option value="real_time">{t('effects.realTime')}</option>
        </select>
      </label>
      {action.duration.type === 'game_time' ? (
        <label className="trigger-field">
          <span>{t('effects.gameSeconds')}</span>
          <input
            type="number"
            min={1}
            max={604800}
            value={action.duration.seconds}
            onChange={(e) => {
              const seconds = Math.round(Number(e.target.value));
              set({
                ...action,
                duration: {
                  type: 'game_time',
                  seconds: Number.isFinite(seconds) ? seconds : 1,
                },
              });
            }}
          />
        </label>
      ) : action.duration.type === 'real_time' ? (
        <label className="trigger-field">
          <span>{t('effects.minutes')}</span>
          <input
            type="number"
            min={1}
            max={10080}
            value={action.duration.minutes}
            onChange={(e) => {
              if (action.duration.type !== 'real_time') return;
              const minutes = Math.round(Number(e.target.value));
              set({
                ...action,
                duration: {
                  type: 'real_time',
                  minutes: Number.isFinite(minutes) ? minutes : 1,
                },
              });
            }}
          />
        </label>
      ) : (
        <label className="trigger-field">
          <span>
            {action.duration.type === 'rounds' ? t('effects.rounds') : t('effects.turns')}
          </span>
          <input
            type="number"
            min={1}
            max={100}
            value={
              action.duration.type === 'rounds' ? action.duration.rounds : action.duration.turns
            }
            onChange={(e) => {
              if (action.duration.type === 'real_time' || action.duration.type === 'game_time')
                return;
              const span = Math.round(Number(e.target.value));
              const value = Number.isFinite(span) ? span : 1;
              set({
                ...action,
                duration:
                  action.duration.type === 'rounds'
                    ? { type: 'rounds', rounds: value }
                    : { type: 'turns', turns: value },
              });
            }}
          />
        </label>
      )}
    </>
  );
}
