import { fireEvent, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { sampleTable, setupTableGrid } from './tableGridTestSetup';

/** jsdom has no native pointer capture; keep real bubbling events and explicit pointer data. */
function pointer(target: HTMLElement, type: string, clientX: number) {
  const event = new MouseEvent(type, { bubbles: true, cancelable: true, clientX });
  Object.defineProperty(event, 'pointerId', { value: 7 });
  fireEvent(target, event);
  return event;
}
function resizer() {
  const handle = screen.getAllByRole('separator')[0];
  if (!handle) throw Error('missing resize handle');
  const capture = vi.fn();
  Object.defineProperty(handle, 'setPointerCapture', { configurable: true, value: capture });
  return { handle, capture };
}

describe('table column resize', () => {
  it('captures the pointer, stops propagation, previews without writing and commits only on up', () => {
    const f = setupTableGrid();
    const { handle, capture } = resizer();
    const bubbled = vi.fn();
    document.addEventListener('pointerdown', bubbled);
    const down = pointer(handle, 'pointerdown', 100);
    document.removeEventListener('pointerdown', bubbled);
    expect(down.defaultPrevented).toBe(true);
    expect(bubbled).not.toHaveBeenCalled();
    expect(capture).toHaveBeenCalledExactlyOnceWith(7);
    pointer(handle, 'pointermove', 150.5);
    expect(f.container.querySelectorAll('col')[1]).toHaveStyle({ width: '190.5px' });
    expect(f.changes).not.toHaveBeenCalled();
    pointer(handle, 'pointerup', 150.5);
    expect(f.table().columns).toEqual([
      { name: 'Item', width: 191 },
      { name: 'Price', width: 100 },
    ]);
    expect(f.container.querySelectorAll('col')[1]).toHaveStyle({ width: '191px' });
    expect(f.changes).toHaveBeenCalledTimes(1);
    pointer(handle, 'pointermove', 900);
    pointer(handle, 'pointerup', 900);
    expect(f.changes).toHaveBeenCalledTimes(1);
  });
  it.each(['pointerup', 'pointercancel'])(
    'clamps preview at MIN_WIDTH and commits also on %s',
    (end) => {
      const f = setupTableGrid();
      const { handle } = resizer();
      pointer(handle, 'pointerdown', 100);
      pointer(handle, 'pointermove', -1000);
      expect(f.container.querySelectorAll('col')[1]).toHaveStyle({ width: '40px' });
      pointer(handle, end, -1000);
      expect(f.table().columns[0]?.width).toBe(40);
      expect(f.changes).toHaveBeenCalledTimes(1);
    },
  );
  it('leaves preview above MAX_WIDTH until final commit clamps it', () => {
    const f = setupTableGrid();
    const { handle } = resizer();
    pointer(handle, 'pointerdown', 0);
    pointer(handle, 'pointermove', 3000);
    expect(f.container.querySelectorAll('col')[1]).toHaveStyle({ width: '3140px' });
    pointer(handle, 'pointerup', 3000);
    expect(f.table().columns[0]?.width).toBe(2000);
  });
  it('does not write without a drag or without a preview movement', () => {
    const f = setupTableGrid();
    const { handle } = resizer();
    pointer(handle, 'pointermove', 300);
    pointer(handle, 'pointerup', 300);
    pointer(handle, 'pointercancel', 300);
    pointer(handle, 'pointerdown', 300);
    pointer(handle, 'pointerup', 300);
    expect(f.changes).not.toHaveBeenCalled();
    expect(f.container.querySelectorAll('col')[1]).toHaveStyle({ width: '140px' });
  });
  it('uses the captured start width for preview and the fresh table for final commit', () => {
    const f = setupTableGrid();
    const { handle } = resizer();
    pointer(handle, 'pointerdown', 100);
    f.update({
      table: {
        ...sampleTable,
        columns: [
          { name: 'Fresh', width: 300 },
          { name: 'Other', width: 200 },
        ],
        rows: [['remote', 'cells']],
      },
    });
    pointer(handle, 'pointermove', 120);
    pointer(handle, 'pointerup', 120);
    expect(f.table()).toEqual({
      columns: [
        { name: 'Fresh', width: 160 },
        { name: 'Other', width: 200 },
      ],
      rows: [['remote', 'cells']],
    });
  });
});
