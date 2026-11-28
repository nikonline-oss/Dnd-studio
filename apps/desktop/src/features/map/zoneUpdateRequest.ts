import type { Intent, ZoneDto } from '@/shared/ipc/client';
import type { IntentRequest } from '@/shared/game/useGame';

type ZonePatch = Omit<Extract<Intent, { kind: 'update_zone' }>, 'kind' | 'id'>;

/** Only the common envelope; callers retain their nullable/omitted field policies. */
export function zoneUpdateRequest(
  zone: Pick<ZoneDto, 'id' | 'version'>,
  patch: ZonePatch,
): IntentRequest {
  return {
    intent: { kind: 'update_zone', id: zone.id, ...patch },
    expectedVersion: zone.version,
  };
}
