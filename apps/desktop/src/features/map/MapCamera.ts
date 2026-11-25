import {
  clampCamera,
  fitCamera,
  panBy,
  wheelFactor,
  zoomAt,
  type Camera,
  type Point,
  type Size,
} from './viewport';
import { CLICK_SLOP_PX, type ScenePointer, type ScenePress } from './sceneInput';

export interface CameraSurface {
  viewport(): { map: Size | null; screen: Size };
  apply(camera: Camera): void;
  setCursor(cursor: string): void;
  idleCursor(): string;
  selectEmpty(): void;
}

/** Camera and pan state. The scene owns transforms, listeners and input priority. */
export class MapCamera {
  private camera: Camera = { x: 0, y: 0, zoom: 1 };
  private pendingFit = false;
  private dragFrom: Point | null = null;
  private panStart: Point | null = null;

  constructor(private readonly surface: CameraSurface) {}

  get zoom(): number {
    return this.camera.zoom;
  }
  get panning(): boolean {
    return this.dragFrom !== null;
  }

  fit(): void {
    const { screen, map } = this.surface.viewport();
    if (!map) return;
    if (screen.width === 0 || screen.height === 0) {
      this.pendingFit = true;
      return;
    }
    this.pendingFit = false;
    this.setCamera(fitCamera(screen, map));
  }

  resize(): void {
    const { screen, map } = this.surface.viewport();
    if (!map) return;
    if (this.pendingFit) {
      this.fit();
    } else {
      this.setCamera(clampCamera(this.camera, screen, map));
    }
  }

  wheel(
    event: Pick<WheelEvent, 'preventDefault' | 'offsetX' | 'offsetY' | 'deltaY' | 'deltaMode'>,
  ): void {
    event.preventDefault();
    const { screen, map } = this.surface.viewport();
    if (!map) return;
    this.setCamera(
      zoomAt(
        this.camera,
        { x: event.offsetX, y: event.offsetY },
        wheelFactor(event.deltaY, event.deltaMode),
        screen,
        map,
      ),
    );
  }

  down(event: ScenePress): void {
    if (event.button !== 0 && event.button !== 1) return;
    this.dragFrom = { x: event.global.x, y: event.global.y };
    this.panStart = event.button === 0 ? { ...this.dragFrom } : null;
    this.surface.setCursor('grabbing');
  }

  move(event: ScenePointer): void {
    const { screen, map } = this.surface.viewport();
    if (!this.dragFrom || !map) return;
    const dx = event.global.x - this.dragFrom.x;
    const dy = event.global.y - this.dragFrom.y;
    this.dragFrom = { x: event.global.x, y: event.global.y };
    this.setCamera(panBy(this.camera, dx, dy, screen, map));
  }

  up(event: ScenePointer): void {
    if (this.dragFrom) {
      const start = this.panStart;
      const clicked =
        start !== null &&
        Math.hypot(event.global.x - start.x, event.global.y - start.y) < CLICK_SLOP_PX;
      this.dragFrom = null;
      this.panStart = null;
      this.surface.setCursor(this.surface.idleCursor());
      if (clicked) this.surface.selectEmpty();
    }
  }

  cancel(): void {
    this.dragFrom = null;
    this.panStart = null;
  }

  private setCamera(camera: Camera): void {
    this.camera = camera;
    this.surface.apply(camera);
  }
}
