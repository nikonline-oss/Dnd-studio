import { describe, expect, it } from 'vitest';
import { setupCamera } from './cameraTestSetup';
import { map } from './sceneTestSetup';
import { tokenView } from './tokenTestSetup';
import { zone } from './zoneTestSetup';
import { Graphics } from './sceneTestPixi';

describe('camera and pan input', () => {
  it('keeps the initial transform without a map and still prevents wheel scrolling', () => {
    const f = setupCamera(null);
    const event = f.wheel(-100);
    f.scene.fit();
    f.resize(1000, 700);
    expect(event.defaultPrevented).toBe(true);
    expect(f.world.position).toMatchObject({ x: 0, y: 0 });
    expect(f.world.scale).toMatchObject({ x: 1, y: 1 });
  });
  it('fits a map and can restore the fit after zoom and pan', () => {
    const f = setupCamera();
    expect(f.world.scale.x).toBeCloseTo(1.9);
    expect(f.world.position).toMatchObject({ x: 20, y: 15 });
    f.wheel(-100);
    f.down(100, 100);
    f.move(200, 150);
    f.up(200, 150);
    f.scene.fit();
    expect(f.world.scale.x).toBeCloseTo(1.9);
    expect(f.world.position).toMatchObject({ x: 20, y: 15 });
  });
  it.each([
    [0, 0],
    [0, 600],
    [800, 0],
  ])('defers fit for canvas %sx%s until resize', (width, height) => {
    const f = setupCamera(map, width, height);
    expect(f.world.scale.x).toBe(1);
    expect(f.world.position).toMatchObject({ x: 0, y: 0 });
    f.resize(800, 600);
    expect(f.world.scale.x).toBeCloseTo(1.9);
    expect(f.world.position).toMatchObject({ x: 20, y: 15 });
  });
  it('clamps the current camera on resize instead of refitting', () => {
    const f = setupCamera();
    f.wheel(-1000);
    expect(f.world.scale.x).toBe(4);
    f.down(100, 100);
    f.move(100000, 100000);
    f.up(100000, 100000);
    f.resize(200, 100);
    expect(f.world.scale.x).toBe(4);
    expect(f.world.position).toMatchObject({ x: 136, y: 36 });
  });
  it('keeps camera state for unchanged map data and refits on a new map or dimensions', () => {
    const f = setupCamera();
    f.wheel(-1000);
    f.scene.show({ ...map, version: 2 }, null, null, true);
    expect(f.world.scale.x).toBe(4);
    f.scene.show({ ...map, id: 'other' }, null, null, true);
    expect(f.world.scale.x).toBeCloseTo(1.9);
    f.wheel(-1000);
    f.scene.show({ ...map, id: 'other', width: 800 }, null, null, true);
    expect(f.world.scale.x).toBeCloseTo(0.95);
  });
  it.each([
    [100, 0],
    [6.25, 1],
    [0.125, 2],
  ])('normalizes wheel delta %s in mode %s', (delta, mode) => {
    const f = setupCamera();
    f.wheel(delta, mode);
    expect(f.world.scale.x).toBeCloseTo(1.9 * Math.exp(-100 / 500));
  });
  it('anchors zoom to canvas offsets and round-trips canvasToMap', () => {
    const f = setupCamera();
    const before = f.scene.canvasToMap(300, 200);
    const event = f.wheel(-100, 0, 300, 200);
    expect(event.offsetX).toBe(300);
    expect(event.offsetY).toBe(200);
    const after = f.scene.canvasToMap(300, 200);
    expect(after.x).toBeCloseTo(before.x);
    expect(after.y).toBeCloseTo(before.y);
    const screen = f.world.toGlobal({ x: 123.5, y: 77.25 });
    const roundTrip = f.scene.canvasToMap(screen.x, screen.y);
    expect(roundTrip.x).toBeCloseTo(123.5);
    expect(roundTrip.y).toBeCloseTo(77.25);
  });
  it('keeps the existing zoom limits including maps smaller than MAX_ZOOM', () => {
    const f = setupCamera();
    f.wheel(-100000);
    expect(f.world.scale.x).toBe(4);
    f.wheel(100000);
    expect(f.world.scale.x).toBeCloseTo(0.95);
    f.scene.show({ ...map, width: 50, height: 50 }, null, null, true);
    f.wheel(-100000);
    expect(f.world.scale.x).toBeCloseTo(11.4);
  });
  for (const button of [0, 1]) {
    it(`pans by CSS deltas and clamps the map with button ${button}`, () => {
      const f = setupCamera();
      f.down(100, 100, button);
      f.move(140, 120);
      f.move(150, 130);
      expect(f.world.position).toMatchObject({ x: 70, y: 45 });
      f.move(100000, -100000);
      f.up(100000, -100000, button);
      expect(f.world.position.x).toBe(736);
      expect(f.world.position.y).toBeCloseTo(64 - 570);
      expect(f.onSelectToken).not.toHaveBeenCalled();
    });
    it.each([3.999, 4])(
      `uses release distance %s for empty click with button ${button}`,
      (distance) => {
        const f = setupCamera();
        f.down(100, 100, button);
        f.move(130, 100);
        f.up(100 + distance, 100, button);
        if (button === 0 && distance < 4)
          expect(f.onSelectToken).toHaveBeenCalledExactlyOnceWith(null);
        else expect(f.onSelectToken).not.toHaveBeenCalled();
        expect(f.app.canvas.style.cursor).toBe('grab');
        const before = { x: f.world.position.x, y: f.world.position.y };
        f.move(200, 200);
        expect(f.world.position).toMatchObject(before);
      },
    );
  }
  it.each([2, 3])('ignores a pan press with button %s', (button) => {
    const f = setupCamera();
    f.down(100, 100, button);
    f.move(140, 120);
    f.up(140, 120, button);
    expect(f.world.position).toMatchObject({ x: 20, y: 15 });
    expect(f.onSelectToken).not.toHaveBeenCalled();
  });
  it.each(['pointercancel', 'pointerupoutside', 'blur'])('cancels pan on %s', (kind) => {
    const f = setupCamera();
    f.down(100, 100);
    f.move(140, 120);
    if (kind === 'blur') window.dispatchEvent(new Event('blur'));
    else f.app.stage.emit(kind, { global: { x: 140, y: 120 } });
    const before = { x: f.world.position.x, y: f.world.position.y };
    f.move(200, 200);
    f.up(100, 100);
    expect(f.world.position).toMatchObject(before);
    expect(f.onSelectToken).not.toHaveBeenCalled();
    expect(f.app.canvas.style.cursor).toBe('grab');
  });
  it('keeps fog left input from panning while middle input can still pan', () => {
    const f = setupCamera();
    f.scene.setTool({ shape: 'rect', kind: 'hide', radius: 20 });
    f.down(100, 100);
    f.move(140, 120);
    f.up(140, 120);
    expect(f.world.position).toMatchObject({ x: 20, y: 15 });
    expect(f.onFog).toHaveBeenCalledOnce();
    f.down(100, 100, 1);
    f.move(140, 120);
    f.up(140, 120, 1);
    expect(f.world.position).toMatchObject({ x: 60, y: 35 });
    expect(f.app.canvas.style.cursor).toBe('crosshair');
  });
  it('keeps combat token input from starting pan', () => {
    const f = setupCamera();
    f.scene.setTokens([tokenView()]);
    f.scene.setCombatMovement(true);
    const sprite = f.world.children[2]?.children[0];
    if (!sprite) throw Error('missing token');
    sprite.emit('pointerdown', f.pointer(35, 35));
    f.app.stage.emit('globalpointermove', f.pointer(105, 105));
    f.app.stage.emit('pointerup', f.pointer(105, 105));
    expect(f.world.position).toMatchObject({ x: 20, y: 15 });
    expect(f.onMoveToken).toHaveBeenCalledOnce();
  });
  it('redraws selected zone handles after zoom at their existing CSS size', () => {
    const f = setupCamera();
    f.scene.setZoneEditing(true);
    f.scene.setZones([zone()], 'a');
    const handles = f.world.children[4]?.children[2];
    if (!(handles instanceof Graphics)) throw Error('missing zone handles');
    const before = handles.commands.find((c) => c.op === 'rect')?.args[2];
    expect(before).toBeCloseTo(160 / f.world.scale.x);
    f.wheel(-100);
    const after = handles.commands.find((c) => c.op === 'rect')?.args[2];
    expect(after).not.toBe(before);
    expect(after).toBeCloseTo(160 / f.world.scale.x);
    expect(f.zoneEdit.onEdit).not.toHaveBeenCalled();
  });
});
