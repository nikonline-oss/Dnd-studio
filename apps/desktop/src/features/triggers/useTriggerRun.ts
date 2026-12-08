import { useState } from 'react';
import { triggerMaps, triggerRunBlock } from '@/shared/game/triggerScope';
import type { Snapshot, TriggerDto } from '@/shared/ipc/client';
import type { TriggerSubmit } from './triggerEditorTypes';

export function useTriggerRun(
  trigger: TriggerDto,
  snapshot: Snapshot | undefined,
  fire: TriggerSubmit,
  dirty: boolean,
) {
  const [fireToken, setFireToken] = useState<string | null>(null);
  const zones = snapshot?.zones ?? [];
  const maps = snapshot?.maps ?? [];
  const fireMaps = triggerMaps(trigger.definition, zones).filter((id) =>
    maps.some((m) => m.id === id),
  );
  const selectedToken = snapshot?.tokens.find((tok) => tok.id === fireToken);
  // One explanation for every reason the Run button is unavailable, so the UI never says
  // "already fired" for a disabled trigger or unsaved edits.
  const runBlock = triggerRunBlock({
    trigger,
    maps: fireMaps,
    tokenId: fireToken,
    token: selectedToken,
    dirty,
    busy: fire.isPending,
  });
  const canRun = runBlock === null;
  const run = () => {
    fire.mutate({ intent: { kind: 'fire_trigger', id: trigger.id, token: fireToken } });
  };
  return { fireToken, setFireToken, canRun, runBlock, run };
}
