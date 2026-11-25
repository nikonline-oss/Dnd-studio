import { describe, expect, it, vi } from 'vitest';
import { setupTokens, square } from './tokenTestSetup';
import type { Grid } from '@/shared/ipc/client';

describe('token input contracts', () => {
  for (const combat of [false, true]) {
    it.each([3.999, 4])(`uses CSS pixel threshold %s at zoom (combat=${combat})`, (distance) => {
      const f = setupTokens(combat);
      const press = f.press();
      f.app.stage.emit('globalpointermove', {
        ...press,
        global: { x: press.global.x + distance, y: press.global.y },
      });
      if (distance < 4) {
        expect(f.sprite.position).toMatchObject({ x: 35, y: 35 });
        expect(f.graphics(6).commands).toEqual([]);
        f.release(105, 105);
        expect(f.onMoveToken).not.toHaveBeenCalled();
      } else {
        f.release(105, 105);
        expect(f.onMoveToken).toHaveBeenCalledExactlyOnceWith({
          id: 'token',
          x: 1680,
          y: 1680,
          final: true,
        });
      }
    });
    it(`ignores a non-left token press (combat=${combat})`, () => {
      const f = setupTokens(combat);
      const press = f.press(35, 35, 1);
      f.move(105, 105);
      f.release(105, 105);
      expect(press.stopPropagation).not.toHaveBeenCalled();
      expect(f.onSelectToken).not.toHaveBeenCalled();
      expect(f.onMoveToken).not.toHaveBeenCalled();
    });
  }
  it.each([false, true])('keeps the grab offset and uses Alt=%s only for ordinary drop', (alt) => {
    const f = setupTokens(false);
    f.press(40, 45);
    f.move(121, 109);
    expect(f.sprite.position).toMatchObject({ x: 116, y: 99 });
    expect(f.onMoveToken).not.toHaveBeenCalled();
    f.release(121, 109, 0, alt);
    expect(f.onMoveToken).toHaveBeenCalledExactlyOnceWith({
      id: 'token',
      x: alt ? 1856 : 1680,
      y: alt ? 1584 : 1680,
      final: true,
    });
  });
  it('uses grid offsets before clamping and rounding to Units16', () => {
    const f = setupTokens(false, { ...square, offset_x: 10, offset_y: 20 });
    f.press();
    f.move(119, 109);
    f.release(119, 109);
    expect(f.onMoveToken).toHaveBeenCalledExactlyOnceWith({
      id: 'token',
      x: 1840,
      y: 2000,
      final: true,
    });
  });
  it('clamps a free ordinary drop to the map and rounds fractional coordinates', () => {
    const f = setupTokens(false);
    f.press();
    f.move(-20, 350);
    expect(f.sprite.position).toMatchObject({ x: 0, y: 300 });
    f.release(12.34, 400, 0, true);
    expect(f.onMoveToken).toHaveBeenCalledExactlyOnceWith({
      id: 'token',
      x: 197,
      y: 4800,
      final: true,
    });
  });
  const grids: Grid[] = [
    { ...square, kind: 'none' },
    { ...square, kind: 'hex_flat' },
    { ...square, kind: 'hex_pointy' },
  ];
  for (const grid of grids) {
    it('keeps ordinary drop unsnapped for ' + grid.kind, () => {
      const f = setupTokens(false, grid);
      f.press();
      f.move(110, 90);
      f.release(110, 90);
      expect(f.onMoveToken).toHaveBeenCalledExactlyOnceWith({
        id: 'token',
        x: 1760,
        y: 1440,
        final: true,
      });
    });
  }
  for (const [kind, x, y] of [
    ['square', 1680, 1680],
    ['none', 1920, 1600],
    ['hex_flat', 1940, 1120],
    ['hex_pointy', 2240, 1940],
  ] as const) {
    it('commits the combat route endpoint on ' + kind + ' even with Alt', () => {
      const f = setupTokens(true, { ...square, kind });
      f.press();
      f.move(120, 100);
      expect(f.sprite.position).toMatchObject({ x: 35, y: 35 });
      f.release(120, 100, 0, true);
      expect(f.onMoveToken).toHaveBeenCalledExactlyOnceWith({ id: 'token', x, y, final: true });
      expect(f.graphics(6).commands).toEqual([]);
    });
  }
  it('does not send a combat no-op after leaving the click threshold within the same cell', () => {
    const f = setupTokens();
    f.press();
    f.move(45, 35);
    f.release(45, 35);
    expect(f.onMoveToken).not.toHaveBeenCalled();
    expect(f.graphics(6).commands).toEqual([]);
  });
  it('uses the current combat token snapshot at release', () => {
    const f = setupTokens();
    f.press();
    f.move(105, 105);
    f.scene.setTokens([{ ...f.view, token: { ...f.view.token, x: 1680, y: 1680, version: 2 } }]);
    f.release(105, 105);
    expect(f.onMoveToken).not.toHaveBeenCalled();
  });
  it('keeps a dropped ordinary token through stale snapshots until acknowledgement', () => {
    const f = setupTokens(false);
    f.press();
    f.move(105, 105);
    f.release(105, 105);
    f.scene.setTokens([f.view]);
    expect(f.sprite.position).toMatchObject({ x: 105, y: 105 });
    f.scene.setTokens([{ ...f.view, token: { ...f.view.token, x: 1680, y: 1680 } }]);
    f.scene.setTokens([f.view]);
    expect(f.sprite.position).toMatchObject({ x: 35, y: 35 });
  });
  it('expires a landing at the existing 3000ms boundary', () => {
    const clock = vi.spyOn(Date, 'now').mockReturnValue(1000);
    const f = setupTokens(false);
    f.press();
    f.move(105, 105);
    f.release(105, 105);
    clock.mockReturnValue(3999);
    f.scene.setTokens([f.view]);
    expect(f.sprite.position).toMatchObject({ x: 105, y: 105 });
    clock.mockReturnValue(4000);
    f.scene.setTokens([f.view]);
    expect(f.sprite.position).toMatchObject({ x: 35, y: 35 });
  });
  for (const combat of [false, true]) {
    for (const transition of ['permission', 'remove', 'tool', 'combat', 'map', 'size', 'cancel']) {
      it(`cancels without a final move on ${transition} (combat=${combat})`, () => {
        const f = setupTokens(combat);
        f.press();
        f.move(105, 105);
        if (transition === 'permission') f.scene.setTokens([{ ...f.view, movable: false }]);
        else if (transition === 'remove') f.scene.setTokens([]);
        else if (transition === 'tool')
          f.scene.setTool({ shape: 'rect', kind: 'hide', radius: 16 });
        else if (transition === 'combat') f.scene.setCombatMovement(!combat);
        else if (transition === 'map') f.scene.show({ ...f.shown, id: 'other' }, null, null, true);
        else if (transition === 'size') f.scene.show({ ...f.shown, width: 500 }, null, null, true);
        else f.app.stage.emit('pointercancel', f.pointer(105, 105));
        f.release(105, 105);
        expect(f.onMoveToken).not.toHaveBeenCalled();
        expect(f.graphics(6).commands).toEqual([]);
        if (transition === 'permission') expect(f.sprite.eventMode).toBe('none');
      });
    }
  }
});
