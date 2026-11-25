import { Graphics } from 'pixi.js';
import { drawShape } from './FogLayer';
import { brushRadius16 } from './fogShapes';
import { drawingShapes, type Drawing } from './sceneDrawing';
import { screenLength16, type Point, type Size } from './viewport';

const REVEAL_PREVIEW = 0xe3aa45;
const HIDE_PREVIEW = 0x0b0a10;
const PREVIEW_ALPHA = 0.45;
const ZONE_PREVIEW = 0x9b7bff;

export class MapToolPreview {
  readonly view = new Graphics();

  constructor() {
    this.view.scale.set(1 / 16);
    this.view.eventMode = 'none';
  }

  clear(): void {
    this.view.clear();
  }

  draw(drawing: Drawing | null, map: Size | null): void {
    this.view.clear();
    if (!drawing || !map) return;
    const color =
      drawing.tool === 'rect' && drawing.zone
        ? ZONE_PREVIEW
        : drawing.kind === 'reveal'
          ? REVEAL_PREVIEW
          : HIDE_PREVIEW;
    for (const shape of drawingShapes(drawing, map)) {
      drawShape(this.view, shape, color, PREVIEW_ALPHA);
    }
  }

  /** The brush outline under the pointer, so the GM sees its size before drawing. */
  brush(at: Point, radius: number, zoom: number): void {
    this.view.clear();
    this.view
      .circle(at.x * 16, at.y * 16, brushRadius16(radius))
      .stroke({ color: 0xffffff, alpha: 0.85, width: screenLength16(1.5, zoom) });
  }
}
