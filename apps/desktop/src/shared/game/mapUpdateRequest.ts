import type { Intent, MapDto } from '@/shared/ipc/client';
import type { IntentRequest } from './useGame';

export type MapUpdatePatch = Partial<Omit<Extract<Intent, { kind: 'update_map' }>, 'kind' | 'id'>>;

/** Only the common request; callers retain validation, snapshot and callback policies. */
export function mapUpdateRequest(
  map: Pick<MapDto, 'id' | 'version'>,
  patch: MapUpdatePatch,
): IntentRequest {
  return {
    intent: {
      kind: 'update_map',
      id: map.id,
      name: patch.name ?? null,
      description: patch.description ?? null,
      grid: patch.grid ?? null,
      visible_to_players: patch.visible_to_players ?? null,
    },
    expectedVersion: map.version,
  };
}
