import { useTranslation } from 'react-i18next';
import { RuleSelect, ChangeModeField, DiceField } from './RuleFields';
import { EffectDurationFields } from './EffectDurationFields';
import type { RuleActionFieldsProps } from './stepActions';

export function EffectActionFields({
  action,
  onChange: set,
  rules,
}: RuleActionFieldsProps<'apply_effect'>) {
  const { t } = useTranslation();
  return (
    <>
      <label className="trigger-field">
        <span>{t('effects.label')}</span>
        <input
          value={action.label}
          maxLength={200}
          onChange={(e) => {
            set({ ...action, label: e.target.value });
          }}
        />
      </label>
      <RuleSelect
        label={t('conditions.title')}
        value={action.condition ?? ''}
        options={rules?.conditions ?? []}
        onChange={(condition) => {
          set({ ...action, condition: condition || null });
        }}
        emptyLabel={t('effects.noCondition')}
      />
      <label className="inline">
        <input
          type="checkbox"
          checked={action.resource !== null}
          onChange={(e) => {
            set({
              ...action,
              resource: e.target.checked ? (rules?.resources[0]?.id ?? '') : null,
              dice: e.target.checked ? '1d6' : null,
            });
          }}
        />
        {t('effects.recurring')}
      </label>
      {action.resource !== null && (
        <>
          <RuleSelect
            label={t('triggers.resource')}
            value={action.resource}
            options={rules?.resources ?? []}
            onChange={(resource) => {
              set({ ...action, resource });
            }}
          />
          <ChangeModeField
            heal={action.heal}
            onChange={(heal) => {
              set({ ...action, heal });
            }}
          />
          <DiceField
            value={action.dice ?? ''}
            onChange={(dice) => {
              set({ ...action, dice });
            }}
          />
        </>
      )}
      <EffectDurationFields action={action} onChange={set} />
    </>
  );
}
