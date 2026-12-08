import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useSnapshotSelect, useSubmitIntent } from '@/shared/game/useGame';
import type { SystemRulesDto, TriggerDto } from '@/shared/ipc/client';
import { ErrorText } from '@/shared/ui/ErrorText';
import { useTriggerDraft } from './useTriggerDraft';
import { useTriggerRun } from './useTriggerRun';
import { triggerDraftErrors } from './triggerDraftErrors';
import { triggerCommands } from './triggerCommands';
import { optionalTriggerExpression } from './triggerConditions';
import { TriggerHeader } from './TriggerHeader';
import { TriggerMapsFields } from './TriggerMapsFields';
import { TriggerEventFields } from './TriggerEventFields';
import { TriggerTokensFields } from './TriggerTokensFields';
import { TriggerStepsFields } from './TriggerStepsFields';
import { TriggerFeedback } from './TriggerFeedback';
import { TriggerFooter } from './TriggerFooter';
import { TriggerDeleteDialog } from './TriggerDeleteDialog';

/** Access and version-keyed lifetime belong to TriggerEditor. */
export function TriggerForm({
  trigger,
  rules,
}: {
  trigger: TriggerDto;
  rules: SystemRulesDto | null;
}) {
  const { t } = useTranslation();
  const submit = useSubmitIntent();
  const fire = useSubmitIntent();
  const snapshot = useSnapshotSelect((s) => s);
  const { initial, draft, dirty, update, discard } = useTriggerDraft(
    trigger,
    snapshot,
    submit.reset,
  );
  const errors = triggerDraftErrors(draft, snapshot, t);
  const busy = submit.isPending || fire.isPending;
  const run = useTriggerRun(trigger, snapshot, fire, dirty);
  const [deleting, setDeleting] = useState(false);
  const commands = triggerCommands({ submit, trigger, draft, dirty, busy, errors });
  const mapIds = draft.map_ids ?? [];
  const maps = snapshot?.maps ?? [];
  const zones = snapshot?.zones ?? [];
  return (
    <form
      className="trigger-editor"
      aria-label={trigger.definition.name}
      onSubmit={(e) => {
        e.preventDefault();
        commands.save();
      }}
    >
      <fieldset disabled={busy} className="trigger-form-fields">
        <TriggerHeader draft={draft} canRun={run.canRun} update={update} />
        <TriggerMapsFields
          mapIds={mapIds}
          maps={maps}
          assets={snapshot?.assets ?? []}
          initialManyMaps={initial.map_ids.length > 1}
          update={update}
        />
        <TriggerEventFields
          event={draft.event}
          rules={rules}
          maps={maps}
          zones={zones}
          mapIds={mapIds}
          update={update}
        />
        <TriggerTokensFields tokens={draft.tokens} update={update} />
        <fieldset className="trigger-section">
          <legend>{t('triggers.ifTitle')}</legend>
          <input
            className="mono"
            aria-label={t('triggers.condition')}
            placeholder={t('triggers.alwaysPlaceholder')}
            value={draft.condition ?? ''}
            onChange={(e) => {
              update({ condition: optionalTriggerExpression(e.target.value) });
            }}
          />
          <p className="muted trigger-hint">{t('triggers.conditionHint')}</p>
        </fieldset>
        <TriggerStepsFields
          draftSteps={draft.steps}
          rules={rules}
          mapIds={mapIds}
          update={update}
        />
        <TriggerFeedback errors={errors} error={submit.error} />
        <TriggerFooter
          dirty={dirty}
          busy={busy}
          hasErrors={errors.length > 0}
          manual={trigger.definition.event.type === 'manual'}
          canRun={run.canRun}
          runBlock={run.runBlock}
          triggerId={trigger.id}
          fireToken={run.fireToken}
          setFireToken={run.setFireToken}
          discard={discard}
          run={run.run}
          onDelete={() => {
            setDeleting(true);
          }}
        />
      </fieldset>
      {deleting && (
        <TriggerDeleteDialog
          busy={busy}
          onConfirm={commands.remove}
          onCancel={() => {
            setDeleting(false);
          }}
        />
      )}
      <ErrorText error={submit.error ?? fire.error} />
    </form>
  );
}
