import { describe, expect, it, vi } from 'vitest';
import { map, setupScene } from './sceneTestSetup';
import { Graphics, Sprite, Text, TilingSprite, renderEvents, textures } from './sceneTestPixi';
import type { ActionPresentation } from '@/shared/ipc/client';

const approximately = (value: number): unknown => expect.closeTo(value, 8);

function zoomTwo(fixture: ReturnType<typeof setupScene>) {
  const wheel = new WheelEvent('wheel', {
    deltaY: -Math.log(2 / fixture.world.scale.x) * 500,
    cancelable: true,
  });
  fixture.app.canvas.dispatchEvent(wheel);
  expect(wheel.defaultPrevented).toBe(true);
  expect(fixture.world.scale.x).toBeCloseTo(2);
}

describe('Map render contracts', () => {
  it.each([
    [8, 8],
    [70, 256 / 70],
    [1024, 1],
  ])('keeps grid sampling for cell size %s', (cell, resolution) => {
    const { scene, app, world, destroy } = setupScene();
    const shown = {
      ...map,
      grid: { ...map.grid, kind: 'square' as const, cell_size: cell, offset_x: -10, offset_y: 20 },
    };
    scene.show(shown, null, null, true);
    expect(app.renderer.generateTexture).toHaveBeenCalledOnce();
    expect(app.renderer.generateTexture.mock.calls[0]?.[0]).toMatchObject({
      frame: { x: 0, y: 0, width: cell, height: cell },
      resolution,
      textureSourceOptions: { autoGenerateMipmaps: true, scaleMode: 'linear' },
    });
    const layer = world.children[1],
      sprite = layer?.children[0];
    expect(sprite).toBeInstanceOf(TilingSprite);
    expect(sprite).toMatchObject({
      width: 400,
      height: 300,
      tileScale: { x: cell / (cell + 1), y: cell / (cell + 1) },
      tilePosition: { x: ((-10 % cell) + cell) % cell, y: 20 % cell },
    });
    scene.show({ ...shown, grid: { ...shown.grid } }, null, null, true);
    expect(app.renderer.generateTexture).toHaveBeenCalledOnce();
    const texture = textures[0];
    scene.show({ ...shown, grid: { ...shown.grid, kind: 'none' } }, null, null, true);
    expect(layer?.children).toEqual([]);
    expect(texture?.destroyed).toBe(1);
    const spriteDestroyed = renderEvents.findIndex(
      (e) => e.op === 'node.destroy' && e.target === sprite,
    );
    expect(spriteDestroyed).toBeLessThan(
      renderEvents.findIndex((e) => e.op === 'texture.destroy' && e.target === texture),
    );
    destroy();
    expect(texture?.destroyed).toBe(1);
  });

  it('keeps tool geometry identical to the committed fog shape and preserves CSS stroke width at zoom', () => {
    const f = setupScene();
    f.scene.show(map, null, null, true);
    zoomTwo(f);
    f.scene.setTool({ shape: 'brush', kind: 'reveal', radius: 16 });
    f.app.stage.emit('globalpointermove', f.pointer(100, 80));
    expect(f.graphics(5).commands).toContainEqual({ op: 'circle', args: [1600, 1280, 256] });
    expect(f.graphics(5).commands).toContainEqual({
      op: 'stroke',
      args: [{ color: 0xffffff, alpha: 0.85, width: approximately(12) }],
    });
    f.scene.setTool({ shape: 'rect', kind: 'hide', radius: 16 });
    f.app.stage.emit('pointerdown', f.pointer(20, 20));
    f.app.stage.emit('globalpointermove', f.pointer(40, 50));
    expect(f.graphics(5).commands).toContainEqual({ op: 'rect', args: [320, 320, 320, 480] });
    f.app.stage.emit('pointerup', f.pointer(40, 50));
    expect(f.onFog).toHaveBeenCalledExactlyOnceWith('hide', [
      { type: 'rect', x: 320, y: 320, width: 320, height: 480 },
    ]);
    expect(f.graphics(5).commands).toEqual([]);
  });

  it('keeps the layer order, movement label and plugin fade at their original scales', () => {
    const f = setupScene();
    f.scene.show({ ...map, grid: { ...map.grid, kind: 'square' } }, null, null, true);
    zoomTwo(f);
    f.scene.setTokens([
      {
        token: {
          id: 'token',
          map_id: map.id,
          character_id: null,
          asset_id: null,
          name: 'T',
          x: 560,
          y: 560,
          scale: 1,
          rotation: 0,
          visible: true,
          layer: 'tokens',
          version: 1,
        },
        movable: true,
        gmOnly: false,
        colorKey: 'token',
        active: false,
        selected: false,
        conditions: 0,
      },
    ]);
    f.scene.setCombatMovement(true);
    f.world.children[2]?.children[0]?.emit('pointerdown', f.pointer(35, 35));
    f.app.stage.emit('globalpointermove', f.pointer(105, 35));
    const label = f.world.children[7];
    expect(label).toBeInstanceOf(Text);
    expect(label).toMatchObject({
      text: '1 cells',
      visible: true,
      scale: { x: approximately(0.5), y: approximately(0.5) },
      position: { x: 111, y: 23 },
    });
    expect(f.graphics(6).commands).toContainEqual({
      op: 'stroke',
      args: [{ color: 0x163e42, alpha: 0.6, width: approximately(48) }],
    });
    expect(f.graphics(6).commands).toContainEqual({
      op: 'circle',
      args: [560, 560, approximately(32)],
    });
    f.scene.showPluginArea(10, 20, 4, '#123456');
    f.scene.showPluginRange(30, 40, 5, true);
    vi.spyOn(Date, 'now').mockReturnValue(10000);
    const effect: ActionPresentation = {
      source: 'token',
      label: 'Effect',
      map: map.id,
      x: 160,
      y: 320,
      radius_cells: 2,
      at_ms: 9000,
      visual: { color: '#abcdef', duration_ms: 2000 },
    };
    f.scene.showPluginEffects(
      [effect, { ...effect, at_ms: 10001 }, { ...effect, at_ms: 8000 }],
      70,
      0.8,
    );
    expect(f.world.children).toHaveLength(11);
    expect(f.world.children[0]?.children[0]).toBeInstanceOf(Graphics);
    expect(f.world.children[1]?.children[0]).toBeInstanceOf(TilingSprite);
    expect(f.world.children[2]?.children[0]?.children[0]).toBeInstanceOf(Graphics);
    expect(f.world.children[3]?.children[0]).toBeInstanceOf(Sprite);
    expect(f.world.children[4]?.children).toHaveLength(3);
    expect(f.graphics(5).scale.x).toBe(1 / 16);
    expect(f.graphics(6).scale.x).toBe(1 / 16);
    expect(f.graphics(8).commands[0]).toEqual({ op: 'circle', args: [10, 20, 4] });
    expect(f.graphics(9).commands[0]).toEqual({ op: 'rect', args: [25, 35, 10, 10] });
    expect(f.graphics(10).commands).toEqual([
      { op: 'circle', args: [10, 20, 140] },
      { op: 'fill', args: [{ color: '#abcdef', alpha: 0.12 }] },
      { op: 'stroke', args: [{ color: '#abcdef', alpha: 0.4, width: 3 }] },
    ]);
    f.scene.cancelMovement();
    expect(label?.visible).toBe(false);
    expect(f.graphics(6).commands).toEqual([]);
  });

  it('keeps screen-sized zone handles separate from fixed-width zone outlines', () => {
    const f = setupScene();
    f.scene.show(map, null, null, true);
    zoomTwo(f);
    f.scene.setZoneEditing(true);
    f.scene.setZones(
      [
        {
          id: 'zone',
          map_id: map.id,
          name: 'Zone',
          shape: { type: 'rect', x: 160, y: 160, width: 160, height: 160 },
          label: null,
          color: 0x123456,
          version: 1,
        },
      ],
      'zone',
    );
    const shapes = f.world.children[4]?.children[0],
      handles = f.world.children[4]?.children[2];
    if (!(shapes instanceof Graphics) || !(handles instanceof Graphics))
      throw Error('missing zone graphics');
    expect(shapes.commands).toContainEqual({
      op: 'stroke',
      args: [{ color: 0xffd166, alpha: 0.85, width: 48 }],
    });
    const rectangles = handles.commands.filter((c) => c.op === 'rect');
    expect(rectangles).toHaveLength(4);
    for (const rectangle of rectangles) {
      expect(rectangle.args[2]).toBeCloseTo(80);
      expect(rectangle.args[3]).toBeCloseTo(80);
    }
    expect(handles.commands).toContainEqual({
      op: 'stroke',
      args: [{ color: 0xffd166, width: approximately(16) }],
    });
  });
});
