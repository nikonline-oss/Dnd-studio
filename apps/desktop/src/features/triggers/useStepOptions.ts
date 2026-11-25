import { useSnapshotSelect } from '@/shared/game/useGame';
import type { TriggerAction } from '@/shared/ipc/client';
import { triggerZoneChoices } from './triggerZones';

/** Keep the current zone available even when it is outside the trigger's bound maps. */
export function useStepOptions(action: TriggerAction, mapIds: string[]) {
  const sounds = (useSnapshotSelect((s) => s.assets) ?? [])
    .filter((a) => a.usage === 'audio')
    .sort((a, b) => (a.original_name ?? '').localeCompare(b.original_name ?? ''));
  const zones = useSnapshotSelect((s) => s.zones) ?? [];
  const maps = useSnapshotSelect((s) => s.maps) ?? [];
  const chosenZoneId =
    action.type === 'change_resource' && action.target?.type === 'zone' ? action.target.id : null;
  const targetZones = triggerZoneChoices(zones, mapIds, chosenZoneId);
  return { sounds, targetZones, maps };
}
