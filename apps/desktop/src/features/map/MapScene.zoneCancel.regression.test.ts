import { describe, expect, it, vi } from 'vitest';
import { map } from './sceneTestSetup';
import { setupZones, shape, zone } from './zoneTestSetup';

const cancellations = [
  'pointercancel',
  'pointerupoutside',
  'blur',
  'mode',
  'switch',
  'hide',
  'resize',
] as const;
function cancel(f: ReturnType<typeof setupZones>, kind: (typeof cancellations)[number]) {
  if (kind === 'blur') window.dispatchEvent(new Event('blur'));
  else if (kind === 'mode') f.scene.setZoneEditing(false);
  else if (kind === 'switch' || kind === 'hide' || kind === 'resize')
    f.scene.show(
      kind === 'hide' ? null : kind === 'resize' ? { ...map, width: 500 } : { ...map, id: 'other' },
      null,
      null,
      true,
    );
  else f.app.stage.emit(kind, f.pointer(110, 100));
}

describe('Zone gesture cancellation regression', () => {
  it.each(['pointercancel', 'pointerupoutside', 'blur'] as const)(
    'does not commit a cancelled zone drag on the next empty click (%s)',
    (kind) => {
      const f = setupZones();
      f.down();
      f.move(110, 100);
      cancel(f, kind);
      f.down(300, 250);
      f.up(300, 250);
      expect(f.zoneEdit.onEdit).not.toHaveBeenCalled();
      expect(f.rect()?.[0]).toBe(800);
    },
  );
  it('restores the unsent preview when zone editing is turned off', () => {
    const f = setupZones();
    f.down();
    f.move(110, 100);
    cancel(f, 'mode');
    f.up(110, 100);
    expect(f.zoneEdit.onEdit).not.toHaveBeenCalled();
    expect(f.rect()?.[0]).toBe(800);
  });
  it.each(['switch', 'hide', 'resize'] as const)(
    'does not commit a previous map gesture after %s',
    (kind) => {
      const f = setupZones();
      f.down();
      f.move(110, 100);
      cancel(f, kind);
      f.down(300, 250);
      f.up(300, 250);
      expect(f.zoneEdit.onEdit).not.toHaveBeenCalled();
    },
  );

  it.each(cancellations)(
    'keeps an already sent override through %s until acknowledgement',
    (kind) => {
      const source = zone(),
        f = setupZones([source]);
      f.drag({ x: 100, y: 100 }, { x: 110, y: 100 });
      expect(f.rect()?.[0]).toBe(960);
      cancel(f, kind);
      expect(f.rect()?.[0]).toBe(960);
      expect(f.zoneEdit.onEdit).toHaveBeenCalledTimes(1);
      f.scene.setZones([{ ...source, version: 8, shape: { ...shape, x: 1000 } }], 'a');
      expect(f.rect()?.[0]).toBe(1000);
    },
  );

  it('starts a fresh label press after cancellation instead of renaming from old click history', () => {
    const f = setupZones(),
      clock = vi.spyOn(performance, 'now').mockReturnValue(1000);
    f.down(2000.5 / 16, 700.5 / 16);
    f.up(2000.5 / 16, 700.5 / 16);
    cancel(f, 'blur');
    clock.mockReturnValue(1300);
    f.down(2000.5 / 16, 700.5 / 16);
    f.up(2000.5 / 16, 700.5 / 16);
    expect(f.zoneEdit.onRename).not.toHaveBeenCalled();
    expect(f.zoneEdit.onEdit).not.toHaveBeenCalled();
  });
});
