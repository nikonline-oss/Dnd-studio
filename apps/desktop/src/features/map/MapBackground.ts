import { Container, Graphics, Sprite, Texture } from 'pixi.js';
import { assetUrl, type AssetDto, type MapDto } from '@/shared/ipc/client';

/** Shown under a map without a background image, so its bounds stay visible. */
const BLANK_MAP_COLOR = 0xd9d4c7;

async function loadBitmap(sha256: string): Promise<ImageBitmap> {
  const response = await fetch(assetUrl(sha256));
  if (!response.ok) throw new Error(`asset ${sha256}: HTTP ${response.status}`);
  return createImageBitmap(await response.blob());
}

/** Scene owns view destruction; this layer owns external textures/bitmaps and load invalidation. */
export class MapBackground {
  readonly view = new Container();
  private tileTextures: Texture[] = [];
  private bitmaps: ImageBitmap[] = [];
  private loadSerial = 0;

  constructor(private readonly onLoadError: (error: unknown) => void) {}

  /** Invalidate before the scene graph is destroyed; late loads close their own bitmaps. */
  invalidate(): void {
    this.loadSerial++;
  }

  set(map: MapDto, asset: AssetDto | null): void {
    const serial = ++this.loadSerial;
    this.releaseResources();
    this.view.removeChildren().forEach((child) => {
      child.destroy();
    });
    // Placeholder until the tiles arrive, and the whole background of a map without an image.
    this.view.addChild(
      new Graphics().rect(0, 0, map.width, map.height).fill({ color: BLANK_MAP_COLOR }),
    );
    if (!asset || asset.tiles.length === 0) return;

    // The image is stretched over the logical map size (ADR-0016).
    const sx = map.width / asset.width;
    const sy = map.height / asset.height;
    void Promise.all(asset.tiles.map((tile) => loadBitmap(tile.sha256))).then(
      (bitmaps) => {
        if (serial !== this.loadSerial) {
          for (const bitmap of bitmaps) bitmap.close();
          return;
        }
        this.bitmaps = bitmaps;
        const layer = new Container();
        asset.tiles.forEach((tile, i) => {
          const bitmap = bitmaps[i];
          if (!bitmap) return;
          const texture = Texture.from(bitmap);
          this.tileTextures.push(texture);
          const sprite = new Sprite(texture);
          sprite.cullable = true;
          sprite.position.set(tile.x * sx, tile.y * sy);
          sprite.scale.set((tile.width * sx) / bitmap.width, (tile.height * sy) / bitmap.height);
          layer.addChild(sprite);
        });
        this.view.removeChildren().forEach((child) => {
          child.destroy();
        });
        this.view.addChild(layer);
      },
      (error: unknown) => {
        if (serial === this.loadSerial) this.onLoadError(error);
      },
    );
  }

  /** Release after the scene graph has stopped using the textures. */
  releaseResources(): void {
    for (const texture of this.tileTextures) texture.destroy(true);
    for (const bitmap of this.bitmaps) bitmap.close();
    this.tileTextures = [];
    this.bitmaps = [];
  }
}
