import type { ZoneDto } from '@/shared/ipc/client';
import type { Handle, Point16, Size16 } from './zoneEdit';
import type { Point } from './viewport';
import type { ScenePointer } from './sceneInput';

/** Handle size in CSS pixels, shared by rendering and hit testing. */
export const HANDLE_PX = 10;
/** Bounds of a rendered label in Units16. */
export interface LabelBox {
  x: number;
  y: number;
  width: number;
  height: number;
}
export type ZoneGrab = { kind: 'move' } | { kind: 'label' } | { kind: 'handle'; handle: Handle };
export interface ZoneDrag {
  zone: ZoneDto;
  grab: ZoneGrab;
  from: Point16;
  start: Point;
  moved: boolean;
}
export interface ZoneOverride {
  zone: ZoneDto;
  sent: boolean;
}
export interface ZoneViewport {
  map: Size16 | null;
  zoom: number;
}
/** Only viewport geometry and the zone renderer; no token, fog or campaign state. */
export interface ZoneEditSurface {
  viewport: () => ZoneViewport;
  toMap16: (event: ScenePointer) => Point16;
  labelBox: (id: string) => LabelBox | undefined;
  setCursor: (cursor: string) => void;
  changed: () => void;
}
