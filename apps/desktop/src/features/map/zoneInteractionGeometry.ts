import {
  clampLabel,
  dragHandle,
  handleAt,
  labelPosition,
  moveShape,
  zoneAt,
  type Point16,
  type Size16,
} from './zoneEdit';
import { screenLength16 } from './viewport';
import { HANDLE_PX, type LabelBox, type ZoneDrag, type ZoneGrab } from './zoneInteractionTypes';
import type { ZoneDto } from '@/shared/ipc/client';

/** Selected handles, then labels in drawing order, then selected/topmost shape. */
export function grabZone(
  zones: ZoneDto[],
  selectedId: string | null,
  at: Point16,
  zoom: number,
  labelBox: (id: string) => LabelBox | undefined,
): { zone: ZoneDto; grab: ZoneGrab } | null {
  const selected = zones.find((z) => z.id === selectedId);
  if (selected) {
    const handle = handleAt(selected.shape, at, screenLength16(HANDLE_PX, zoom));
    if (handle) return { zone: selected, grab: { kind: 'handle', handle } };
  }
  const onLabel = (zone: ZoneDto) => {
    const box = labelBox(zone.id);
    return (
      box !== undefined &&
      at.x >= box.x &&
      at.x <= box.x + box.width &&
      at.y >= box.y &&
      at.y <= box.y + box.height
    );
  };
  const labelled = [...(selected ? [selected] : []), ...[...zones].reverse()].find(onLabel);
  if (labelled) return { zone: labelled, grab: { kind: 'label' } };
  const inside = selected && zoneAt([selected], at) ? selected : zoneAt(zones, at);
  return inside ? { zone: inside, grab: { kind: 'move' } } : null;
}

/** Drag geometry only; the caller decides when to commit or cancel it. */
export function zoneFromDrag(
  drag: Pick<ZoneDrag, 'zone' | 'grab' | 'from'>,
  at: Point16,
  map: Size16,
): ZoneDto {
  const dx = at.x - drag.from.x;
  const dy = at.y - drag.from.y;
  const { zone, grab } = drag;
  switch (grab.kind) {
    case 'move': {
      // A name the GM placed moves with the zone; the default one follows it anyway.
      const moved = moveShape(zone.shape, dx, dy, map);
      const label = zone.label
        ? clampLabel({ x: zone.label.x + moved.dx, y: zone.label.y + moved.dy }, map)
        : null;
      return { ...zone, shape: moved.shape, label };
    }
    case 'handle':
      return { ...zone, shape: dragHandle(zone.shape, grab.handle, at, map) };
    case 'label': {
      const from = labelPosition(zone);
      return { ...zone, label: clampLabel({ x: from.x + dx, y: from.y + dy }, map) };
    }
  }
}
