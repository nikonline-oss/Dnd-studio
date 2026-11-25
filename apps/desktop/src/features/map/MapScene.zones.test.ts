import { describe, expect, it, vi } from 'vitest';
import { map } from './sceneTestSetup';
import { setupZones, shape, zone } from './zoneTestSetup';

describe('Zone editing input contract', () => {
  it.each([
    [null, 'b'],
    ['a', 'a'],
  ] as const)('uses selected shape before topmost shape (selected=%s)', (selected, expected) => {
    const a = zone(),
      b = zone('b', { ...shape, x: 1000, y: 1000 });
    const f = setupZones([a, b], selected);
    f.move(100, 100);
    expect(f.app.canvas.style.cursor).toBe('move');
    f.drag({ x: 100, y: 100 }, { x: 110, y: 100 });
    expect(f.edit()?.[0]).toMatchObject({ id: expected, version: 7 });
    expect(f.zoneEdit.onEdit).toHaveBeenCalledTimes(1);
    if (selected === null) expect(f.zoneEdit.onSelect).toHaveBeenCalledWith('b');
    else expect(f.zoneEdit.onSelect).not.toHaveBeenCalled();
  });

  it.each([
    [null, 'b'],
    ['a', 'a'],
  ] as const)('uses selected label before reversed labels (selected=%s)', (selected, expected) => {
    const f = setupZones([zone(), zone('b')], selected);
    f.drag({ x: 2000.5 / 16, y: 700.5 / 16 }, { x: 2000.5 / 16 + 20, y: 700.5 / 16 + 10 });
    expect(f.edit()).toEqual([
      expect.objectContaining({ id: expected, version: 7 }),
      { label: { x: 2320, y: 860 } },
    ]);
  });

  it.each([
    [3.999, false],
    [4, true],
  ] as const)('starts a drag at four CSS pixels (distance=%s)', (distance, moved) => {
    const source = zone(),
      f = setupZones([source]);
    f.down();
    const event = f.pointer(100, 100);
    event.global.x += distance;
    f.app.stage.emit('globalpointermove', event);
    f.app.stage.emit('pointerup', event);
    expect(f.zoneEdit.onEdit).toHaveBeenCalledTimes(moved ? 1 : 0);
    if (moved) {
      expect(f.edit()).toEqual([
        source,
        { shape: { ...shape, x: 834 }, label: { x: 2034, y: 700 } },
      ]);
      expect(f.rect()?.[0]).toBe(834);
    }
    expect(source.shape).toEqual(shape);
    expect(source.label).toEqual({ x: 2000, y: 700 });
  });

  it.each([
    [399, true],
    [400, false],
  ] as const)('renames a label strictly before 400ms (elapsed=%s)', (elapsed, renamed) => {
    const f = setupZones(),
      clock = vi.spyOn(performance, 'now').mockReturnValue(1000);
    f.down(2000.5 / 16, 700.5 / 16);
    f.up(2000.5 / 16, 700.5 / 16);
    clock.mockReturnValue(1000 + elapsed);
    f.down(2000.5 / 16, 700.5 / 16);
    f.up(2000.5 / 16, 700.5 / 16);
    expect(f.zoneEdit.onRename).toHaveBeenCalledTimes(renamed ? 1 : 0);
    expect(f.zoneEdit.onEdit).not.toHaveBeenCalled();
  });

  it('grabs the selected handle before a label on it, keeping the opposite rectangle corner', () => {
    const source = { ...zone(), label: { x: 800, y: 800 } },
      f = setupZones([source]);
    f.move(50, 50);
    expect(f.app.canvas.style.cursor).toBe('crosshair');
    f.drag({ x: 50, y: 50 }, { x: 40, y: 40 });
    expect(f.edit()).toEqual([
      source,
      { shape: { type: 'rect', x: 640, y: 640, width: 1760, height: 1360 } },
    ]);
  });

  it('changes only the grabbed vertex of a polygon part of a union', () => {
    const source = zone('a', {
        type: 'union',
        parts: [shape, { type: 'polygon', points: [3000, 800, 4000, 800, 3000, 1800] }],
      }),
      f = setupZones([source]);
    f.drag({ x: 250, y: 50 }, { x: 260, y: 60 });
    expect(f.edit()).toEqual([
      source,
      {
        shape: {
          type: 'union',
          parts: [shape, { type: 'polygon', points: [3000, 800, 4160, 960, 3000, 1800] }],
        },
      },
    ]);
  });

  it('clamps the moved zone as a whole and moves its label by the actual delta', () => {
    const source = zone(),
      f = setupZones([source]);
    f.drag({ x: 100, y: 100 }, { x: 390, y: 290 });
    expect(f.edit()).toEqual([
      source,
      { shape: { ...shape, x: 4800, y: 3600 }, label: { x: 6000, y: 3500 } },
    ]);
    f.up(390, 290);
    expect(f.zoneEdit.onEdit).toHaveBeenCalledTimes(1);
  });

  it.each(['version', 'removed'] as const)('keeps a sent override until %s changes', (kind) => {
    const source = zone(),
      f = setupZones([source]);
    f.drag({ x: 100, y: 100 }, { x: 110, y: 100 });
    expect(f.rect()?.[0]).toBe(960);
    f.scene.setZones([source], 'a');
    expect(f.rect()?.[0]).toBe(960);
    f.scene.setZones(
      kind === 'removed' ? [] : [{ ...source, version: 8, shape: { ...shape, x: 1000 } }],
      'a',
    );
    expect(f.rect()?.[0]).toBe(kind === 'removed' ? undefined : 1000);
    expect(f.zoneEdit.onEdit).toHaveBeenCalledTimes(1);
  });

  it('does not clear an unsent preview through the rejection API but clears the sent one', () => {
    const f = setupZones();
    f.down();
    f.move(110, 100);
    f.scene.clearZoneOverride();
    expect(f.rect()?.[0]).toBe(960);
    f.up(110, 100);
    expect(f.zoneEdit.onEdit).toHaveBeenCalledTimes(1);
    f.scene.clearZoneOverride();
    expect(f.rect()?.[0]).toBe(800);
  });

  it('does not send a patch when a moved pointer returns to the original shape', () => {
    const f = setupZones();
    f.down();
    f.move(110, 100);
    f.move(100, 100);
    f.up();
    expect(f.zoneEdit.onEdit).not.toHaveBeenCalled();
    expect(f.rect()?.[0]).toBe(800);
  });

  it('stops the active grab on a mode switch without sending an edit', () => {
    const f = setupZones();
    f.down();
    f.move(110, 100);
    f.scene.setZoneEditing(false);
    f.up(110, 100);
    expect(f.zoneEdit.onEdit).not.toHaveBeenCalled();
  });

  it('deselects on empty space and keeps the existing pan behavior', () => {
    const f = setupZones(),
      before = { x: f.world.position.x, y: f.world.position.y };
    f.down(300, 250);
    f.move(310, 260);
    f.up(310, 260);
    expect(f.zoneEdit.onSelect).toHaveBeenCalledExactlyOnceWith(null);
    expect(f.zoneEdit.onEdit).not.toHaveBeenCalled();
    expect(f.world.position.x).toBeCloseTo(before.x + 19);
    expect(f.world.position.y).toBeCloseTo(before.y + 19);
    expect(f.app.screen).toEqual({ width: 800, height: 600 });
    expect(map.width).toBe(400);
  });
});
