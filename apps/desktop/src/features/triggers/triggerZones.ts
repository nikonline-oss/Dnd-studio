import type { ZoneDto } from '@/shared/ipc/client';
/** Preserve a selected zone outside the bound maps, in snapshot order. */
export function triggerZoneChoices(zones: ZoneDto[], mapIds: string[], selectedId: string | null) {
  return zones.filter((zone) => mapIds.includes(zone.map_id) || zone.id === selectedId);
}
