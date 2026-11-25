import type { ActionAim } from '@/shared/state/actionAim';
import type { MapDto, Snapshot } from '@/shared/ipc/client';
import type { Point } from './viewport';
import type { tokenPosition } from './tokenMath';
import { mapActionAvailability } from './mapActionLookup';

/** Resolve the first hit and reach after the scene has shown the clamped point preview. */
export function mapActionPoint(
  snapshot: Snapshot | undefined,
  map: MapDto,
  aim: ActionAim,
  at: Point,
  point: ReturnType<typeof tokenPosition>,
): NonNullable<ActionAim['point']> {
  const target = snapshot?.tokens.find(
    (token) =>
      token.map_id === map.id &&
      Math.hypot(token.x / 16 - at.x, token.y / 16 - at.y) <=
        (map.grid.cell_size * token.scale) / 2,
  );
  const source = snapshot?.tokens.find((t) => t.id === aim.source);
  const range = mapActionAvailability(snapshot?.rules_view, aim.source, aim.action.id)?.range_cells;
  const destination = !aim.action.radius_cells && target ? target : point;
  const dx = source ? Math.abs(destination.x - source.x) / (16 * map.grid.cell_size) : Infinity;
  const dy = source ? Math.abs(destination.y - source.y) / (16 * map.grid.cell_size) : Infinity;
  const distance =
    aim.action.distance_metric === 'chebyshev' ? Math.max(dx, dy) : Math.hypot(dx, dy);
  return {
    ...point,
    target: target?.id ?? null,
    valid:
      range !== undefined &&
      distance <=
        range +
          (!aim.action.radius_cells && source && target
            ? Math.max(0, (source.scale + target.scale) / 2 - 1)
            : 0) +
          1 / (16 * map.grid.cell_size),
  };
}
