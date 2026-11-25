import { expect } from 'vitest';
import { map, setupScene } from './sceneTestSetup';
import { Graphics } from './sceneTestPixi';
import type { ZoneDto, ZoneShape } from '@/shared/ipc/client';

export const shape = { type: 'rect', x: 800, y: 800, width: 1600, height: 1200 } as const;
export function zone(id = 'a', geometry: ZoneShape = shape): ZoneDto {
  return {
    id,
    map_id: map.id,
    name: id,
    shape: geometry,
    label: { x: 2000, y: 700 },
    color: 0x123456,
    version: 7,
  };
}
export function setupZones(zones = [zone()], selected: string | null = 'a') {
  const f = setupScene();
  f.scene.show(map, null, null, true);
  f.scene.setZoneEditing(true);
  f.scene.setZones(zones, selected);
  const shapes = f.world.children[4]?.children[0];
  if (!(shapes instanceof Graphics)) throw Error('missing zone shapes');
  const down = (x = 100, y = 100) => {
    f.app.stage.emit('pointerdown', f.pointer(x, y));
  };
  const move = (x: number, y: number) => {
    f.app.stage.emit('globalpointermove', f.pointer(x, y));
  };
  const up = (x = 100, y = 100) => {
    f.app.stage.emit('pointerup', f.pointer(x, y));
  };
  const drag = (from: { x: number; y: number }, to: { x: number; y: number }) => {
    down(from.x, from.y);
    move(to.x, to.y);
    up(to.x, to.y);
  };
  const rect = () => shapes.commands.find((c) => c.op === 'rect')?.args;
  const edit = () => {
    const call = f.zoneEdit.onEdit.mock.calls.at(-1);
    expect(call).toBeDefined();
    return call;
  };
  return { ...f, shapes, rect, down, move, up, drag, edit };
}
