import { map, setupScene } from './sceneTestSetup';
import type { FogTool } from './sceneTypes';

export function setupDrawing(tool: FogTool, shown = map) {
  const f = setupScene();
  f.scene.show(shown, null, null, true);
  f.scene.setTool(tool);
  const down = (x: number, y: number, button = 0) => {
    f.app.stage.emit('pointerdown', f.pointer(x, y, button));
  };
  const move = (x: number, y: number) => {
    f.app.stage.emit('globalpointermove', f.pointer(x, y));
  };
  const up = (x: number, y: number, button = 0) => {
    f.app.stage.emit('pointerup', f.pointer(x, y, button));
  };
  return { ...f, shown, down, move, up };
}
