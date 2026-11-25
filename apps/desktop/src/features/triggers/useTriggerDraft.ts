import { useState } from 'react';
import { triggerMaps } from '@/shared/game/triggerScope';
import type { Snapshot, TriggerDef, TriggerDto } from '@/shared/ipc/client';

/** The parent Form is keyed by the authoritative version. Discard only resets its draft. */
export function useTriggerDraft(
  trigger: TriggerDto,
  snapshot: Snapshot | undefined,
  resetError: () => void,
) {
  const initial = {
    ...trigger.definition,
    map_ids: triggerMaps(trigger.definition, snapshot?.zones ?? []),
  };
  const [draft, setDraft] = useState<TriggerDef>(initial);
  const dirty = JSON.stringify(draft) !== JSON.stringify(initial);
  const update = (patch: Partial<TriggerDef>) => {
    resetError();
    setDraft((d) => ({ ...d, ...patch }));
  };
  const discard = () => {
    setDraft(initial);
    resetError();
  };
  return { initial, draft, dirty, update, discard };
}
