import { useTranslation } from 'react-i18next';
import type { ActionFieldsProps } from './stepActions';

/** The attack/check fields of a damage step (a `change_resource` action with `attack`). */
export function AttackFields({ action, onChange }: ActionFieldsProps<'change_resource'>) {
  const { t } = useTranslation();
  const attack = action.attack;
  if (attack == null) return null;
  return (
    <>
      <label className="trigger-field">
        <span>{t('triggers.attackDice')}</span>
        <input
          className="mono"
          value={attack.dice}
          onChange={(e) => {
            onChange({ ...action, attack: { ...attack, dice: e.target.value } });
          }}
        />
      </label>
      <label className="trigger-field">
        <span>{t('triggers.attackHit')}</span>
        <input
          className="mono"
          value={attack.hit}
          onChange={(e) => {
            onChange({ ...action, attack: { ...attack, hit: e.target.value } });
          }}
        />
      </label>
      <p className="muted trigger-hint">{t('triggers.attackHint')}</p>
    </>
  );
}
