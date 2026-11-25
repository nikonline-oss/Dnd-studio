import { BrushStroke, brushRadius16 } from './fogShapes';
import { drawingShapes, type Drawing } from './sceneDrawing';
import type { FogTool } from './sceneTypes';
import type { ScenePointer } from './sceneInput';
import type { MapToolPreview } from './MapToolPreview';
import type { Point, Size } from './viewport';
import type { FogOpKind, FogShape, ZoneShape } from '@/shared/ipc/client';

export interface DrawingSurface {
  viewport(): { map: Size | null; zoom: number };
  toMap(event: ScenePointer): Point;
}

/** Active tool and drawing state; rendering and event routing remain with their owners. */
export class FogInteraction {
  private tool: FogTool | null = null;
  private drawing: Drawing | null = null;

  constructor(
    private readonly preview: MapToolPreview,
    private readonly surface: DrawingSurface,
    private readonly onFog: (kind: FogOpKind, shapes: FogShape[]) => void,
    private readonly onZone: (shape: ZoneShape) => void,
  ) {}

  get active(): boolean {
    return this.tool !== null;
  }
  get hasDrawing(): boolean {
    return this.drawing !== null;
  }

  setTool(tool: FogTool | null): void {
    this.tool = tool;
    this.cancel();
  }

  down(event: ScenePointer): void {
    const tool = this.tool;
    const { map } = this.surface.viewport();
    if (!tool || !map) return;
    const at = this.surface.toMap(event);
    if (tool.shape === 'rect' || tool.shape === 'zone') {
      const zone = tool.shape === 'zone';
      this.drawing = { tool: 'rect', kind: tool.kind, from: at, to: at, zone };
    } else {
      const stroke = new BrushStroke(brushRadius16(tool.radius), map);
      stroke.add(at);
      this.drawing = { tool: 'brush', kind: tool.kind, stroke };
    }
    this.drawPreview();
  }

  move(event: ScenePointer): void {
    const drawing = this.drawing;
    if (!drawing) return;
    const at = this.surface.toMap(event);
    if (drawing.tool === 'rect') drawing.to = at;
    else drawing.stroke.add(at);
    this.drawPreview();
  }

  /** Finishes the last drawing; pointer release does not add a new sample. */
  up(): void {
    const drawing = this.drawing;
    const { map } = this.surface.viewport();
    if (drawing && map) {
      this.cancel();
      const shapes = drawingShapes(drawing, map);
      const [rect] = shapes;
      if (drawing.tool === 'rect' && drawing.zone) {
        if (rect?.type === 'rect' && rect.width > 0 && rect.height > 0) this.onZone(rect);
      } else if (shapes.length > 0) {
        this.onFog(drawing.kind, shapes);
      }
    }
  }

  hover(event: ScenePointer): void {
    if (this.tool?.shape === 'brush') {
      this.preview.brush(this.surface.toMap(event), this.tool.radius, this.surface.viewport().zoom);
    }
  }

  cancel(): void {
    this.drawing = null;
    this.preview.clear();
  }

  private drawPreview(): void {
    this.preview.draw(this.drawing, this.surface.viewport().map);
  }
}
