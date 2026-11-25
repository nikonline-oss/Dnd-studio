import { map, setupScene } from './sceneTestSetup';
import type { MapDto } from '@/shared/ipc/client';

export function setupCamera(shown: MapDto | null = map, width = 800, height = 600) {
  const f = setupScene();
  Object.assign(f.app.screen, { width, height });
  f.scene.show(shown, null, null, true);
  const handlers = f.app.renderer.on.mock.calls as unknown as [string, () => void][];
  const resizeHandler = handlers.find(([name]) => name === 'resize')?.[1];
  if (!resizeHandler) throw Error('missing resize handler');
  const resize = (nextWidth: number, nextHeight: number) => {
    Object.assign(f.app.screen, { width: nextWidth, height: nextHeight });
    resizeHandler();
  };
  const wheel = (deltaY: number, deltaMode = 0, x = 0, y = 0) => {
    const event = new WheelEvent('wheel', {
      deltaY,
      deltaMode,
      clientX: x,
      clientY: y,
      cancelable: true,
    });
    f.app.canvas.dispatchEvent(event);
    return event;
  };
  const event = (x: number, y: number, button = 0) => ({ global: { x, y }, button });
  const down = (x: number, y: number, button = 0) => {
    f.app.stage.emit('pointerdown', event(x, y, button));
  };
  const move = (x: number, y: number) => {
    f.app.stage.emit('globalpointermove', event(x, y));
  };
  const up = (x: number, y: number, button = 0) => {
    f.app.stage.emit('pointerup', event(x, y, button));
  };
  return { ...f, shown, resize, wheel, down, move, up };
}
