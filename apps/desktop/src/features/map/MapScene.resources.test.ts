import { waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { asset, decodeBitmap, fetchAsset, map, setupScene, tile } from './sceneTestSetup';
import { Graphics, Sprite, renderEvents, textures } from './sceneTestPixi';

describe('Map background resource lifecycle', () => {
  it('keeps the placeholder until every tile is ready, preserves tile order and caches by asset and size', async () => {
    const first = tile('first'),
      second = tile('second', 64, 32),
      background = asset('a', ['first', 'second']);
    const { scene, world } = setupScene();
    scene.show(map, background, null, true);
    const layer = world.children[0];
    expect(layer?.children[0]).toBeInstanceOf(Graphics);
    first.load();
    await waitFor(() => {
      expect(decodeBitmap).toHaveBeenCalledTimes(1);
    });
    expect(layer?.children[0]).toBeInstanceOf(Graphics);
    second.load();
    await waitFor(() => {
      expect(textures.filter((t) => t.bitmap)).toHaveLength(2);
    });
    const sprites = layer?.children[0]?.children as Sprite[];
    expect(sprites.map((s) => s.texture?.bitmap)).toEqual([first.bitmap, second.bitmap]);
    expect(
      sprites.map((s) => [s.position.x, s.position.y, s.scale.x, s.scale.y, s.cullable]),
    ).toEqual([
      [0, 0, 3.125, 4.6875, true],
      [200, 0, 3.125, 9.375, true],
    ]);
    scene.show({ ...map }, { ...background }, null, true);
    expect(fetchAsset).toHaveBeenCalledTimes(2);
    const nextFirst = tile('first'),
      nextSecond = tile('second', 64, 32);
    scene.show({ ...map, width: 800 }, background, null, true);
    expect(fetchAsset).toHaveBeenCalledTimes(4);
    expect(first.close).toHaveBeenCalledTimes(1);
    expect(second.close).toHaveBeenCalledTimes(1);
    nextFirst.load();
    nextSecond.load();
    await waitFor(() => {
      expect(textures.filter((t) => t.bitmap)).toHaveLength(4);
    });
  });

  it('closes a late old load without replacing the current background', async () => {
    const old = tile('old'),
      current = tile('current');
    const { scene, world, onError } = setupScene();
    scene.show(map, asset('old', ['old']), null, true);
    scene.show({ ...map, id: 'other' }, asset('current', ['current']), null, true);
    current.load();
    await waitFor(() => {
      expect(textures.filter((t) => t.bitmap)).toHaveLength(1);
    });
    old.load();
    await waitFor(() => {
      expect(old.close).toHaveBeenCalledTimes(1);
    });
    expect(textures.filter((t) => t.bitmap).map((t) => t.bitmap)).toEqual([current.bitmap]);
    expect(world.children[0]?.children[0]?.children[0]).toMatchObject({
      texture: { bitmap: current.bitmap },
    });
    expect(current.close).not.toHaveBeenCalled();
    expect(onError).not.toHaveBeenCalled();
  });

  it('invalidates a pending load on destroy and removes all listeners without adding late nodes', async () => {
    const pending = tile('pending');
    const { scene, app, world, destroy, onError } = setupScene();
    scene.show(map, asset('a', ['pending']), null, true);
    destroy();
    expect(app.stage.children).toEqual([]);
    expect(world.destroyed).toBe(true);
    expect([...app.stage.handlers.values()].every((list) => list.length === 0)).toBe(true);
    expect(app.renderer.off).toHaveBeenCalledWith('resize', expect.any(Function));
    pending.load();
    await waitFor(() => {
      expect(pending.close).toHaveBeenCalledTimes(1);
    });
    expect(textures.filter((t) => t.bitmap)).toEqual([]);
    expect(onError).not.toHaveBeenCalled();
  });

  it('ignores stale failures and reports the current failure once', async () => {
    const old = tile('old'),
      current = tile('current'),
      error = new Error('tile failed');
    const { scene, onError } = setupScene();
    scene.show(map, asset('old', ['old']), null, true);
    scene.show(map, asset('current', ['current']), null, true);
    old.fail(new Error('stale'));
    current.fail(error);
    await waitFor(() => {
      expect(onError).toHaveBeenCalledExactlyOnceWith(error);
    });
  });

  it('reports an HTTP failure without decoding a bitmap', async () => {
    const missing = tile('missing');
    const { scene, onError } = setupScene();
    scene.show(map, asset('a', ['missing']), null, true);
    missing.http(404);
    await waitFor(() => {
      expect(onError).toHaveBeenCalledWith(new Error('asset missing: HTTP 404'));
    });
    expect(decodeBitmap).not.toHaveBeenCalled();
  });

  it('keeps an in-flight background valid while the map is hidden', async () => {
    const pending = tile('pending'),
      background = asset('a', ['pending']);
    const { scene, world } = setupScene();
    scene.show(map, background, null, true);
    scene.show(null, null, null, false);
    expect(world.visible).toBe(false);
    pending.load();
    await waitFor(() => {
      expect(textures.filter((t) => t.bitmap)).toHaveLength(1);
    });
    scene.show(map, background, null, true);
    expect(world.visible).toBe(true);
    expect(fetchAsset).toHaveBeenCalledTimes(1);
    expect(pending.close).not.toHaveBeenCalled();
  });

  it('destroys the scene graph before releasing its external texture and bitmap', async () => {
    const loaded = tile('loaded');
    const { scene, world, destroy } = setupScene();
    scene.show(map, asset('a', ['loaded']), null, true);
    loaded.load();
    await waitFor(() => {
      expect(textures.filter((t) => t.bitmap)).toHaveLength(1);
    });
    const texture = textures.find((t) => t.bitmap);
    destroy();
    const order = renderEvents.map((e) => e.op);
    const graph = renderEvents.findIndex((e) => e.op === 'node.destroy' && e.target === world);
    expect(graph).toBeLessThan(
      renderEvents.findIndex((e) => e.op === 'texture.destroy' && e.target === texture),
    );
    expect(order.lastIndexOf('texture.destroy')).toBeLessThan(order.lastIndexOf('bitmap.close'));
    expect(texture?.destroyed).toBe(1);
    expect(loaded.close).toHaveBeenCalledTimes(1);
  });
});
