import { describe, expect, it } from 'vitest';
import { setupDrawing } from './fogTestSetup';
import { map } from './sceneTestSetup';
import type { FogShape } from '@/shared/ipc/client';

const rect = { shape: 'rect', kind: 'reveal', radius: 20 } as const;
const brush = { ...rect, shape: 'brush' } as const;

describe('map drawing input', () => {
  for (const tool of [rect, { ...rect, kind: 'hide' }, { ...rect, shape: 'zone' }] as const) {
    it(`finishes ${tool.shape}/${tool.kind} using the last move rather than release coordinates`, () => {
      const f = setupDrawing(tool);
      f.down(80, 60);
      f.move(20, 10);
      expect(f.onFog).not.toHaveBeenCalled();
      expect(f.onZone).not.toHaveBeenCalled();
      f.up(200, 200);
      const shape = { type: 'rect', x: 320, y: 160, width: 960, height: 800 };
      if (tool.shape === 'zone') {
        expect(f.onZone).toHaveBeenCalledExactlyOnceWith(shape);
        expect(f.onFog).not.toHaveBeenCalled();
      } else {
        expect(f.onFog).toHaveBeenCalledExactlyOnceWith(tool.kind, [shape]);
        expect(f.onZone).not.toHaveBeenCalled();
      }
      expect(f.graphics(5).commands).toEqual([]);
      f.up(300, 250);
      expect(f.onFog.mock.calls.length + f.onZone.mock.calls.length).toBe(1);
      expect(f.onSelectToken).not.toHaveBeenCalled();
    });
  }
  for (const shape of ['rect', 'zone'] as const) {
    it(`clips and rounds a reverse ${shape} to Units16`, () => {
      const f = setupDrawing({ ...rect, shape });
      f.down(500, 20.125);
      f.move(-10, 10.0625);
      f.up(10, 10);
      const expected = { type: 'rect', x: 0, y: 161, width: 6400, height: 161 };
      if (shape === 'zone') expect(f.onZone).toHaveBeenCalledExactlyOnceWith(expected);
      else expect(f.onFog).toHaveBeenCalledExactlyOnceWith('reveal', [expected]);
    });
    it.each(['click', 'line', 'outside'])(`does not send an empty ${shape}: %s`, (kind) => {
      const f = setupDrawing({ ...rect, shape });
      if (kind === 'click') f.down(10, 10);
      else if (kind === 'line') {
        f.down(10, 10);
        f.move(10, 100);
      } else {
        f.down(-20, 10);
        f.move(-10, 100);
      }
      f.up(200, 200);
      expect(f.onFog).not.toHaveBeenCalled();
      expect(f.onZone).not.toHaveBeenCalled();
      expect(f.graphics(5).commands).toEqual([]);
    });
  }
  it.each(['reveal', 'hide'] as const)('a brush click is one dot (%s)', (kind) => {
    const f = setupDrawing({ ...brush, kind });
    f.down(10, 20);
    f.up(200, 200);
    expect(f.onFog).toHaveBeenCalledExactlyOnceWith(kind, [
      { type: 'brush', radius: 320, points: [160, 320] },
    ]);
    expect(f.onZone).not.toHaveBeenCalled();
  });
  it('filters nearby brush points and preserves the half-radius boundary', () => {
    const f = setupDrawing(brush);
    f.down(10, 20);
    f.move(15, 20);
    f.move(20, 20);
    f.move(30, 20);
    f.up(200, 200);
    expect(f.onFog).toHaveBeenCalledExactlyOnceWith('reveal', [
      { type: 'brush', radius: 320, points: [160, 320, 320, 320, 480, 320] },
    ]);
  });
  it.each([
    [0, 64],
    [10000, 4096],
  ])('clamps brush radius %s and map coordinates', (radius, stored) => {
    const f = setupDrawing({ ...brush, radius });
    f.down(-10, 400);
    f.up(20, 20);
    expect(f.onFog).toHaveBeenCalledExactlyOnceWith('reveal', [
      { type: 'brush', radius: stored, points: [0, 4800] },
    ]);
  });
  it('emits connected long-stroke chunks in their original order', () => {
    const f = setupDrawing({ ...brush, radius: 4 }, { ...map, width: 4000, height: 3000 });
    f.down(0, 10);
    for (let i = 1; i < 514; i++) f.move(i * 3, 10);
    expect(f.onFog).not.toHaveBeenCalled();
    f.up(3000, 10);
    const shapes: FogShape[] = f.onFog.mock.calls[0]?.[1] as FogShape[];
    expect(f.onFog).toHaveBeenCalledTimes(1);
    expect(shapes.map((s) => (s.type === 'brush' ? s.points.length / 2 : 0))).toEqual([512, 3]);
    expect(shapes[0]).toMatchObject({ type: 'brush', radius: 64 });
    if (shapes[0]?.type !== 'brush') throw Error('brush expected');
    expect(shapes[0].points.slice(-2)).toEqual([24528, 160]);
    expect(shapes[1]).toEqual({
      type: 'brush',
      radius: 64,
      points: [24528, 160, 24576, 160, 24624, 160],
    });
  });
  it.each([0.5, 2])('keeps brush hover outline at zoom %s without sending a drawing', (zoom) => {
    const f = setupDrawing(brush);
    f.app.canvas.dispatchEvent(
      new WheelEvent('wheel', {
        deltaY: -Math.log(zoom / f.world.scale.x) * 500,
        cancelable: true,
      }),
    );
    f.move(100, 80);
    expect(f.graphics(5).commands).toContainEqual({ op: 'circle', args: [1600, 1280, 320] });
    const stroke = f.graphics(5).commands.find((c) => c.op === 'stroke');
    const options = stroke?.args[0] as { width: number } | undefined;
    expect(options?.width).toBeCloseTo(24 / f.world.scale.x, 8);
    expect(f.onFog).not.toHaveBeenCalled();
    expect(f.onZone).not.toHaveBeenCalled();
  });
  for (const tool of [rect, brush]) {
    for (const transition of ['tool', 'hide', 'map', 'size', 'cancel', 'outside', 'blur']) {
      it(`cancels ${tool.shape} on ${transition} without sending on a later release`, () => {
        const f = setupDrawing(tool);
        f.down(10, 20);
        f.move(50, 80);
        if (transition === 'tool') f.scene.setTool(null);
        else if (transition === 'hide') f.scene.show(null, null, null, true);
        else if (transition === 'map') f.scene.show({ ...f.shown, id: 'other' }, null, null, true);
        else if (transition === 'size') f.scene.show({ ...f.shown, width: 500 }, null, null, true);
        else if (transition === 'blur') window.dispatchEvent(new Event('blur'));
        else
          f.app.stage.emit(
            transition === 'cancel' ? 'pointercancel' : 'pointerupoutside',
            f.pointer(50, 80),
          );
        f.up(100, 100);
        expect(f.onFog).not.toHaveBeenCalled();
        expect(f.onZone).not.toHaveBeenCalled();
        expect(f.graphics(5).commands).toEqual([]);
      });
    }
  }
  it.each(['rect', 'brush', 'zone'] as const)('middle button pans with %s active', (shape) => {
    const f = setupDrawing({ ...rect, shape });
    const before = { x: f.world.position.x, y: f.world.position.y };
    const down = f.pointer(100, 100, 1);
    f.app.stage.emit('pointerdown', down);
    const moved = { ...down, global: { x: down.global.x + 40, y: down.global.y + 20 } };
    f.app.stage.emit('globalpointermove', moved);
    f.app.stage.emit('pointerup', moved);
    expect(f.world.position).toMatchObject({ x: before.x + 40, y: before.y + 20 });
    expect(f.onFog).not.toHaveBeenCalled();
    expect(f.onZone).not.toHaveBeenCalled();
    expect(f.onSelectToken).not.toHaveBeenCalled();
  });
  it('clears the preview before notifying the host', () => {
    const f = setupDrawing(rect);
    f.onFog.mockImplementation(() => {
      expect(f.graphics(5).commands).toEqual([]);
    });
    f.down(10, 10);
    f.move(20, 30);
    f.up(40, 50);
    expect(f.onFog).toHaveBeenCalledOnce();
  });
});
