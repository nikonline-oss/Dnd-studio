import { useTranslation } from 'react-i18next';
import { RuleSelect } from './RuleFields';
import type { RuleActionFieldsProps } from './stepActions';

export function ConditionActionFields({
  action,
  onChange: set,
  rules,
}: RuleActionFieldsProps<'add_condition' | 'remove_condition'>) {
  const { t } = useTranslation();
  return (
    <RuleSelect
      label={t('conditions.title')}
      value={action.condition}
      options={rules?.conditions ?? []}
      onChange={(condition) => {
        set({ ...action, condition });
      }}
    />
  );
}
