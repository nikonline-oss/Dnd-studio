import { map, setupScene } from './sceneTestSetup';
import type { TokenView } from './TokenLayer';
import type { Grid } from '@/shared/ipc/client';

export const square: Grid = { kind: 'square', cell_size: 70, offset_x: 0, offset_y: 0 };
export function tokenView(): TokenView {
  return {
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
  };
}

/** Real scene methods and registered pointer handlers; only the GPU is replaced. */
export function setupTokens(combat = true, grid = square) {
  const f = setupScene();
  const shown = { ...map, grid };
  const view = tokenView();
  f.scene.show(shown, null, null, true);
  f.scene.setTokens([view]);
  f.scene.setCombatMovement(combat);
  const sprite = f.world.children[2]?.children[0];
  if (!sprite) throw Error('missing token sprite');
  const press = (x = 35, y = 35, button = 0) => {
    const event = f.pointer(x, y, button);
    sprite.emit('pointerdown', event);
    return event;
  };
  const move = (x: number, y: number) => {
    f.app.stage.emit('globalpointermove', f.pointer(x, y));
  };
  const release = (x: number, y: number, button = 0, altKey = false) => {
    f.app.stage.emit('pointerup', { ...f.pointer(x, y, button), altKey });
  };
  return { ...f, shown, view, sprite, press, move, release };
}
