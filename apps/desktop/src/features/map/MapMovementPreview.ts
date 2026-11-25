import { Graphics, Text } from 'pixi.js';
import i18n from '@/shared/i18n';
import type { Grid } from '@/shared/ipc/client';
import { movementDistance } from './movementPath';
import { screenLength16, type Point } from './viewport';

const MOVEMENT_PATH = 0x163e42;

export class MapMovementPreview {
  readonly path = new Graphics();
  readonly label = new Text({
    text: '',
    style: {
      fontFamily: 'Segoe UI',
      fontSize: 13,
      fill: 0xffffff,
      stroke: { color: 0x16232b, width: 4 },
    },
  });

  constructor() {
    this.path.scale.set(1 / 16);
    this.label.visible = false;
    this.label.eventMode = 'none';
  }

  clearPath(): void {
    this.path.clear();
  }

  hide(): void {
    this.label.visible = false;
  }

  draw(path: Point[] | null, grid: Grid | null, zoom: number): void {
    if (!path || path.length < 2 || !grid) return;
    const first = path[0];
    if (!first) return;
    const lineWidth = screenLength16(6, zoom);
    const radius = screenLength16(4, zoom);
    this.path.moveTo(first.x * 16, first.y * 16);
    for (const point of path.slice(1)) this.path.lineTo(point.x * 16, point.y * 16);
    this.path.stroke({ color: MOVEMENT_PATH, alpha: 0.6, width: lineWidth });
    for (const point of path) {
      this.path
        .circle(point.x * 16, point.y * 16, radius)
        .fill({ color: MOVEMENT_PATH, alpha: 0.5 });
    }
    const end = path.at(-1);
    if (end) {
      this.label.text = `${movementDistance(path, grid).toLocaleString(i18n.language, { maximumFractionDigits: 1 })} ${i18n.t(grid.kind === 'none' ? 'maps.distanceUnits' : 'maps.distanceCells')}`;
      this.label.position.set(end.x + 12 / zoom, end.y - 24 / zoom);
      this.label.scale.set(1 / zoom);
      this.label.visible = true;
    }
  }
}
