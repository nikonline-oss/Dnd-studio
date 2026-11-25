import { useTranslation } from 'react-i18next';
import type { SystemRulesDto, TriggerAction, TriggerStep } from '@/shared/ipc/client';
import { IconButton } from '@/shared/ui/IconButton';
import { ACTION_TYPES, newAction, type ActionType } from './stepActions';
import { StepActionFields } from './StepActionFields';
import { optionalTriggerExpression } from './triggerConditions';

export { ACTION_TYPES, newAction, type ActionType } from './stepActions';

/** One step of a trigger: the action, its parameters and its own condition. */
export function StepEditor({
  step,
  index,
  count,
  rules,
  mapIds,
  onChange,
  onMove,
  onRemove,
}: {
  step: TriggerStep;
  index: number;
  count: number;
  rules: SystemRulesDto | null;
  /** Maps the trigger is bound to; zone targets are chosen from their zones. */
  mapIds: string[];
  onChange: (step: TriggerStep) => void;
  onMove: (delta: -1 | 1) => void;
  onRemove: () => void;
}) {
  const { t } = useTranslation();
  const action = step.action;
  const set = (next: TriggerAction) => {
    onChange({ ...step, action: next });
  };
  return (
    <li className="trigger-step" aria-label={t('triggers.stepN', { n: index + 1 })}>
      <div className="trigger-step-head">
        <span className="trigger-step-n">{index + 1}</span>
        <select
          aria-label={t('triggers.action')}
          value={action.type}
          onChange={(e) => {
            set(newAction(e.target.value as ActionType, rules));
          }}
        >
          {ACTION_TYPES.map((type) => (
            <option key={type} value={type}>
              {t(`triggers.actions.${type}`)}
            </option>
          ))}
        </select>
        <IconButton
          icon="chevron"
          className="up"
          label={t('triggers.up')}
          disabled={index === 0}
          onClick={() => {
            onMove(-1);
          }}
        />
        <IconButton
          icon="chevron"
          className="down"
          label={t('triggers.down')}
          disabled={index === count - 1}
          onClick={() => {
            onMove(1);
          }}
        />
        <IconButton icon="trash" label={t('triggers.removeStep')} onClick={onRemove} />
      </div>
      <div className="trigger-step-body">
        <StepActionFields action={action} rules={rules} mapIds={mapIds} onChange={set} />
        <label className="trigger-field">
          <span>{t('triggers.when')}</span>
          <input
            className="mono"
            placeholder={t('triggers.alwaysPlaceholder')}
            value={step.when ?? ''}
            onChange={(e) => {
              onChange({ ...step, when: optionalTriggerExpression(e.target.value) });
            }}
          />
        </label>
      </div>
    </li>
  );
}
