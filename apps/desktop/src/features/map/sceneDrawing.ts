import { rectFromDrag, type BrushStroke } from './fogShapes';
import type { Point, Size } from './viewport';
import type { FogOpKind, FogShape } from '@/shared/ipc/client';

export type Drawing =
  | { tool: 'rect'; kind: FogOpKind; from: Point; to: Point; zone: boolean }
  | { tool: 'brush'; kind: FogOpKind; stroke: BrushStroke };

/** The shapes the current drawing would send. */
export function drawingShapes(drawing: Drawing, map: Size): FogShape[] {
  if (drawing.tool === 'brush') return drawing.stroke.shapes();
  const rect = rectFromDrag(drawing.from, drawing.to, map);
  return rect ? [rect] : [];
}
