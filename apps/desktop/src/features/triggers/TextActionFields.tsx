import { useTranslation } from 'react-i18next';
import { DiceField } from './RuleFields';
import type { ActionFieldsProps } from './stepActions';

export function TextActionFields({
  action,
  onChange: set,
}: ActionFieldsProps<'chat' | 'roll' | 'give_item' | 'start_combat'>) {
  const { t } = useTranslation();
  switch (action.type) {
    case 'chat':
      return (
        <>
          <label className="trigger-field">
            <span>{t('triggers.text')}</span>
            <textarea
              rows={2}
              maxLength={1000}
              value={action.text}
              onChange={(e) => {
                set({ ...action, text: e.target.value });
              }}
            />
          </label>
          <label className="inline">
            <input
              type="checkbox"
              checked={action.gm_only}
              onChange={(e) => {
                set({ ...action, gm_only: e.target.checked });
              }}
            />
            {t('triggers.gmOnly')}
          </label>
        </>
      );
    case 'roll':
      return (
        <>
          <DiceField
            value={action.dice}
            onChange={(dice) => {
              set({ ...action, dice });
            }}
          />
          <label className="trigger-field">
            <span>{t('triggers.rollLabel')}</span>
            <input
              value={action.label}
              onChange={(e) => {
                set({ ...action, label: e.target.value });
              }}
            />
          </label>
          <p className="muted trigger-hint">{t('triggers.rollHint')}</p>
        </>
      );
    case 'give_item':
      return (
        <label className="trigger-field">
          <span>{t('items.name')}</span>
          <input
            value={action.name}
            maxLength={200}
            onChange={(e) => {
              set({ ...action, name: e.target.value });
            }}
          />
        </label>
      );
    case 'start_combat':
      return <p className="muted trigger-hint">{t('triggers.startCombatHint')}</p>;
    default:
      return null;
  }
}
