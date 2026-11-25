import { afterEach, beforeEach, vi } from 'vitest';
import type { Application } from 'pixi.js';
import { MapScene, type ZoneEditCallbacks } from './MapScene';
import { Container, Graphics, Rectangle, Texture, renderEvents, textures } from './sceneTestPixi';
import type { AssetDto, MapDto } from '@/shared/ipc/client';

vi.mock('pixi.js', async () => await import('./sceneTestPixi'));
vi.mock('@/shared/ipc/client', () => ({ assetUrl: (sha: string) => `asset://${sha}` }));

const cleanups: (() => void)[] = [];
const responses = new Map<string, Promise<Response>>();
const bitmaps = new Map<string, ImageBitmap>();
export const fetchAsset = vi.fn<(url: string) => Promise<Response>>();
export const decodeBitmap = vi.fn<(blob: Blob) => Promise<ImageBitmap>>();
beforeEach(() => {
  renderEvents.length = 0;
  textures.length = 0;
  responses.clear();
  bitmaps.clear();
  fetchAsset.mockReset().mockImplementation((url) => {
    const response = responses.get(url.replace('asset://', ''));
    if (!response) throw Error(`unexpected asset ${url}`);
    return response;
  });
  decodeBitmap.mockReset().mockImplementation(async (blob) => {
    const key = await blob.text();
    const bitmap = bitmaps.get(key);
    if (!bitmap) throw Error(`unexpected bitmap ${key}`);
    return bitmap;
  });
  vi.stubGlobal('fetch', fetchAsset);
  vi.stubGlobal('createImageBitmap', decodeBitmap);
});
afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

export const map: MapDto = {
  id: 'map',
  name: 'Map',
  background_asset_id: null,
  width: 400,
  height: 300,
  visible_to_players: false,
  version: 1,
  grid: { kind: 'none', cell_size: 70, offset_x: 0, offset_y: 0 },
};
export const asset = (id: string, hashes: string[]): AssetDto => ({
  id,
  usage: 'map',
  sha256: 'a'.repeat(64),
  mime: 'image/png',
  size_bytes: 1,
  original_name: null,
  width: 128,
  height: 64,
  display_sha256: null,
  thumbnail_sha256: 'b'.repeat(64),
  version: 1,
  tiles: hashes.map((sha256, i) => ({ sha256, x: i * 64, y: 0, width: 64, height: 64 })),
});
export function tile(sha: string, width = 64, height = 64) {
  const close = vi.fn(() => {
    renderEvents.push({ op: 'bitmap.close', target: bitmap });
  });
  const bitmap: ImageBitmap = {
    width,
    height,
    close,
  };
  bitmaps.set(sha, bitmap);
  let resolve: (response: Response) => void = () => {};
  let reject: (error: Error) => void = () => {};
  const promise = new Promise<Response>((yes, no) => {
    resolve = yes;
    reject = no;
  });
  responses.set(sha, promise);
  return {
    bitmap,
    close,
    load: () => {
      resolve(new Response(sha));
    },
    fail: (error: Error) => {
      reject(error);
    },
    http: (status: number) => {
      resolve(new Response('', { status }));
    },
  };
}
export function setupScene() {
  const onError = vi.fn(),
    onFog = vi.fn(),
    onMoveToken = vi.fn(),
    onSelectToken = vi.fn(),
    onZone = vi.fn();
  const zoneEdit = {
    onSelect: vi.fn<ZoneEditCallbacks['onSelect']>(),
    onEdit: vi.fn<ZoneEditCallbacks['onEdit']>(),
    onRename: vi.fn<ZoneEditCallbacks['onRename']>(),
  };
  const app = {
    stage: new Container(),
    canvas: document.createElement('canvas'),
    screen: { width: 800, height: 600 },
    renderer: {
      on: vi.fn(),
      off: vi.fn(),
      render: vi.fn(),
      generateTexture: vi.fn(
        ({ frame }: { frame: Rectangle }) =>
          new Texture(Math.ceil(frame.width) + 1, Math.ceil(frame.height) + 1),
      ),
    },
  };
  const scene = new MapScene(
    app as unknown as Application,
    onError,
    onFog,
    onMoveToken,
    onSelectToken,
    onZone,
    zoneEdit,
  );
  const world = app.stage.children[0];
  if (!world) throw Error('missing world');
  let destroyed = false;
  const destroy = () => {
    if (!destroyed) {
      destroyed = true;
      scene.destroy();
    }
  };
  cleanups.push(destroy);
  const graphics = (index: number) => {
    const node = world.children[index];
    if (!(node instanceof Graphics)) throw Error('missing graphics');
    return node;
  };
  const pointer = (x: number, y: number, button = 0) => ({
    global: world.toGlobal({ x, y }),
    button,
    altKey: false,
    stopPropagation: vi.fn(),
  });
  return {
    scene,
    app,
    world,
    onError,
    onFog,
    onMoveToken,
    onSelectToken,
    onZone,
    zoneEdit,
    destroy,
    graphics,
    pointer,
  };
}
