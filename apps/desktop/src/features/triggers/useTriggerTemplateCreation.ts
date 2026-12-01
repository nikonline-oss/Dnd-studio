import { useState } from 'react';
import { useCampaign, useSnapshotSelect, useSubmitIntent } from '@/shared/game/useGame';
import type { TriggerDef, TriggerTemplateDto } from '@/shared/ipc/client';
import { uuidv7 } from '@/shared/ipc/uuid';
import { useSelection } from '@/shared/state/selection';
import { fillTemplate } from './fillTemplate';
import type { TriggerTemplateDialogProps } from './triggerTemplateTypes';

/** Keeps the existing captured DTO and sequential trigger/card creation, without new effects. */
export function useTriggerTemplateCreation({
  onClose,
  boardId,
  position,
}: Required<TriggerTemplateDialogProps>) {
  const submit = useSubmitIntent();
  const { data: campaign } = useCampaign();
  const boardExists = useSnapshotSelect((s) => s.boards.some((b) => b.id === boardId));
  const isGm = campaign?.role === 'gm' || campaign?.role === 'co_gm';
  const openTrigger = useSelection((s) => s.openTrigger);
  const templates =
    useSnapshotSelect((s) =>
      s.plugins.flatMap((p) => (p.trigger_templates ?? []).map((tpl) => ({ plugin: p.id, tpl }))),
    ) ?? [];
  const [chosen, setChosen] = useState<TriggerTemplateDto | null>(null);
  const [values, setValues] = useState<Record<string, string>>({});
  const complete = chosen?.params.every((p) => (values[p.id] ?? '').trim() !== '') ?? false;

  const create = async () => {
    if (!chosen || !complete || submit.isPending) return;
    const id = uuidv7();
    // The blanks make it a TriggerDef; the core checks every field.
    const definition = fillTemplate(chosen.definition, values, chosen.params) as TriggerDef;
    try {
      await submit.mutateAsync({
        intent: {
          kind: 'create_trigger',
          id,
          definition: { ...definition, map_ids: definition.map_ids ?? [] },
        },
      });
      await submit.mutateAsync({
        intent: {
          kind: 'create_board_node',
          id: uuidv7(),
          board_id: boardId,
          content: { type: 'trigger', id },
          x: position.x,
          y: position.y,
          width: 4160,
          height: 2400,
          visibility: 'gm',
        },
      });
      openTrigger(id);
      onClose();
    } catch {
      // Keep the filled template visible; the mutation displays the rejection.
    }
  };

  return {
    submit,
    boardExists,
    isGm,
    templates,
    chosen,
    setChosen,
    values,
    setValues,
    complete,
    create,
  };
}

export type TriggerTemplateCreation = ReturnType<typeof useTriggerTemplateCreation>;
