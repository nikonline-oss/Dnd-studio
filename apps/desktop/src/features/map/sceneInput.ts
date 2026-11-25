import type { Point } from './viewport';

/** A press that moves less than this CSS distance is a click, shared by map gestures. */
export const CLICK_SLOP_PX = 4;

/** Shared input coordinates; Pixi stays in the scene adapter. */
export interface ScenePointer {
  global: Point;
}

export interface ScenePress extends ScenePointer {
  button: number;
}
