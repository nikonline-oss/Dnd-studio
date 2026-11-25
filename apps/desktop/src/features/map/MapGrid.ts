import {
  Container,
  Graphics,
  Rectangle,
  TilingSprite,
  type Application,
  type Texture,
} from 'pixi.js';
import { gridPattern } from './gridPattern';
import type { MapDto } from '@/shared/ipc/client';

const GRID_COLOR = 0x000000;
const GRID_ALPHA = 0.35;
/** The grid texture is drawn at least this many pixels wide, so it stays sharp when zoomed. */
const GRID_TEXTURE_PX = 256;

/** The scene destroys view nodes; this layer separately owns the generated texture. */
export class MapGrid {
  readonly view = new Container();
  private gridTexture: Texture | null = null;

  constructor(private readonly app: Application) {}

  set(map: MapDto): void {
    this.view.removeChildren().forEach((child) => {
      child.destroy();
    });
    this.releaseResources();
    const pattern = gridPattern(map.grid);
    if (!pattern) return;

    const cell = new Graphics();
    for (const [x1, y1, x2, y2] of pattern.segments) cell.moveTo(x1, y1).lineTo(x2, y2);
    cell.stroke({ color: GRID_COLOR, alpha: GRID_ALPHA, width: pattern.lineWidth });
    const resolution = Math.min(8, Math.max(1, GRID_TEXTURE_PX / pattern.width));
    // The frame clips the hexes that stick out of one period.
    const texture = this.app.renderer.generateTexture({
      target: cell,
      frame: new Rectangle(0, 0, pattern.width, pattern.height),
      resolution,
      // Zoomed out, a cell shrinks ~10× on screen: without mipmaps thin lines alias away or
      // show up at random. The texture is one cell, so mipmaps cost nothing (unlike tiles).
      textureSourceOptions: { autoGenerateMipmaps: true, scaleMode: 'linear' },
    });
    cell.destroy();
    this.gridTexture = texture;
    const sprite = new TilingSprite({ texture, width: map.width, height: map.height });
    // Corrects the rounding of the texture to whole pixels.
    sprite.tileScale.set(pattern.width / texture.width, pattern.height / texture.height);
    sprite.tilePosition.set(pattern.originX, pattern.originY);
    this.view.addChild(sprite);
  }

  releaseResources(): void {
    this.gridTexture?.destroy(true);
    this.gridTexture = null;
  }
}
