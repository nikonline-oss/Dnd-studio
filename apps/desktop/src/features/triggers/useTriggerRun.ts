import { useState } from 'react';
import { canFireTrigger, triggerMaps } from '@/shared/game/triggerScope';
import type { Snapshot, TriggerDto } from '@/shared/ipc/client';
import type { TriggerSubmit } from './triggerEditorTypes';

export function useTriggerRun(
  trigger: TriggerDto,
  snapshot: Snapshot | undefined,
  fire: TriggerSubmit,
) {
  const [fireToken, setFireToken] = useState<string | null>(null);
  const zones = snapshot?.zones ?? [];
  const maps = snapshot?.maps ?? [];
  const fireMaps = triggerMaps(trigger.definition, zones).filter((id) =>
    maps.some((m) => m.id === id),
  );
  const selectedToken = snapshot?.tokens.find((tok) => tok.id === fireToken);
  const canRun =
    canFireTrigger(trigger, fireMaps, selectedToken?.map_id) &&
    (!fireToken || !!selectedToken) &&
    (!fireToken ||
      trigger.definition.tokens.length === 0 ||
      trigger.definition.tokens.includes(fireToken));
  const run = () => {
    fire.mutate({ intent: { kind: 'fire_trigger', id: trigger.id, token: fireToken } });
  };
  return { fireToken, setFireToken, canRun, run };
}
