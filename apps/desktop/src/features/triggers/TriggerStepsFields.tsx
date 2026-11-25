import { useTranslation } from 'react-i18next';
import type { SystemRulesDto, TriggerStep } from '@/shared/ipc/client';
import { StepEditor } from './StepEditor';
import { newAction } from './stepActions';
import type { TriggerUpdate } from './triggerEditorTypes';

export function TriggerStepsFields({
  draftSteps,
  rules,
  mapIds,
  update,
}: {
  draftSteps: TriggerStep[];
  rules: SystemRulesDto | null;
  mapIds: string[];
  update: TriggerUpdate;
}) {
  const { t } = useTranslation();
  return (
    <fieldset className="trigger-section">
      <legend>{t('triggers.thenTitle')}</legend>
      <ol className="trigger-steps">
        {draftSteps.map((step, index) => (
          <StepEditor
            key={index}
            step={step}
            index={index}
            count={draftSteps.length}
            rules={rules}
            mapIds={mapIds}
            onChange={(next) => {
              update({ steps: draftSteps.map((s, i) => (i === index ? next : s)) });
            }}
            onMove={(delta) => {
              const steps = [...draftSteps];
              const [moved] = steps.splice(index, 1);
              if (moved) steps.splice(index + delta, 0, moved);
              update({ steps });
            }}
            onRemove={() => {
              update({ steps: draftSteps.filter((_, i) => i !== index) });
            }}
          />
        ))}
      </ol>
      <button
        type="button"
        onClick={() => {
          update({ steps: [...draftSteps, { when: null, action: newAction('chat', rules) }] });
        }}
      >
        {t('triggers.addStep')}
      </button>
    </fieldset>
  );
}
