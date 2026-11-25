import type { TriggerDef, TriggerDto } from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';
import type { TriggerSubmit } from './triggerEditorTypes';

export function triggerCommands({
  submit,
  trigger,
  draft,
  dirty,
  busy,
  errors,
}: {
  submit: TriggerSubmit;
  trigger: TriggerDto;
  draft: TriggerDef;
  dirty: boolean;
  busy: boolean;
  errors: string[];
}) {
  const save = () => {
    if (busy || !dirty || errors.length) return;
    submit.mutate({
      intent: { kind: 'update_trigger', id: trigger.id, definition: draft },
      expectedVersion: trigger.version,
    });
  };
  const remove = () => {
    if (busy) return;
    submit.mutate(
      { intent: { kind: 'delete_trigger', id: trigger.id }, expectedVersion: trigger.version },
      {
        onSuccess: () => {
          useSelection.getState().closeTab({ kind: 'trigger', id: trigger.id });
        },
      },
    );
  };
  return { save, remove };
}
