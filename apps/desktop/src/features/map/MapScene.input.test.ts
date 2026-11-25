import { describe, expect, it } from 'vitest';
import { setupTokens } from './tokenTestSetup';

describe('token movement gestures', () => {
  for (const combat of [false, true]) {
    it(`a click only selects, and hovering afterwards never moves (combat=${combat})`, () => {
      const f = setupTokens(combat);
      f.press();
      f.release(35, 35);
      f.move(105, 105);
      f.app.stage.emit('pointerdown', f.pointer(105, 105));
      f.release(105, 105);
      expect(f.onSelectToken).toHaveBeenCalledWith('token');
      expect(f.onMoveToken).not.toHaveBeenCalled();
      expect(f.graphics(6).commands).toEqual([]);
    });
    it(`commits a held drag once, only on release (combat=${combat})`, () => {
      const f = setupTokens(combat);
      f.press();
      f.move(105, 105);
      expect(f.onMoveToken).not.toHaveBeenCalled();
      if (combat)
        expect(f.graphics(6).commands).toContainEqual({ op: 'lineTo', args: [1680, 1680] });
      f.release(105, 105, 1);
      expect(f.onMoveToken).not.toHaveBeenCalled();
      f.release(105, 105);
      expect(f.onMoveToken).toHaveBeenCalledExactlyOnceWith({
        id: 'token',
        x: 1680,
        y: 1680,
        final: true,
      });
      f.release(175, 175);
      expect(f.onMoveToken).toHaveBeenCalledTimes(1);
    });
    for (const cancel of ['escape', 'outside', 'blur']) {
      it(`cancels a held drag on ${cancel} without committing on release (combat=${combat})`, () => {
        const f = setupTokens(combat);
        f.press();
        f.move(105, 105);
        if (cancel === 'escape') f.scene.cancelMovement();
        else if (cancel === 'outside') f.app.stage.emit('pointerupoutside', f.pointer(105, 105));
        else window.dispatchEvent(new Event('blur'));
        f.release(105, 105);
        expect(f.onMoveToken).not.toHaveBeenCalled();
        expect(f.sprite.position).toMatchObject({ x: 35, y: 35 });
        expect(f.graphics(6).commands).toEqual([]);
      });
    }
  }
  for (const button of [0, 1])
    it(`pans empty map with button ${button}`, () => {
      const f = setupTokens();
      const start = { x: f.world.position.x, y: f.world.position.y };
      const down = f.pointer(100, 100, button);
      f.app.stage.emit('pointerdown', down);
      const moved = { ...down, global: { x: down.global.x + 40, y: down.global.y + 20 } };
      f.app.stage.emit('globalpointermove', moved);
      f.app.stage.emit('pointerup', moved);
      expect(f.world.position).toMatchObject({ x: start.x + 40, y: start.y + 20 });
      expect(f.onMoveToken).not.toHaveBeenCalled();
    });
});
