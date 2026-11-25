import type { Grid } from '@/shared/ipc/client';
import type { Point, Size } from './viewport';
import type { ScenePointer, ScenePress } from './sceneInput';

export interface TokenPointer extends ScenePress {
  altKey: boolean;
}

/** The interaction reads the current scene context without owning camera or map state. */
export interface TokenSurface {
  viewport(): { map: Size | null; grid: Grid | null; zoom: number };
  toMap(event: ScenePointer): Point;
  hasTool(): boolean;
  grabbable(): boolean;
  setCursor(cursor: string): void;
  idleCursor(): string;
}
