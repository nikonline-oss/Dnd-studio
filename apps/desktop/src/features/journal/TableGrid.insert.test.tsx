import { fireEvent, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { sampleTable, setupTableGrid } from './tableGridTestSetup';

describe('picked table links', () => {
  it('inserts into the selected cell once per changed value using current table props', () => {
    const inserted = vi.fn();
    const f = setupTableGrid({ onInserted: inserted });
    fireEvent.click(f.cell(1, 1));
    f.update({
      table: {
        ...sampleTable,
        rows: [
          ['fresh', 'data'],
          ['server', 'value'],
        ],
      },
      insertIntoActive: '[One](https://example.com)',
    });
    expect(f.table().rows).toEqual([
      ['fresh', 'data'],
      ['server', '[One](https://example.com)'],
    ]);
    expect(f.changes).toHaveBeenCalledTimes(1);
    expect(inserted).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(f.grid(), { key: 'ArrowLeft' });
    f.update({ onInserted: vi.fn() });
    expect(f.changes).toHaveBeenCalledTimes(1);
    f.update({ insertIntoActive: null });
    f.update({ insertIntoActive: '[Two](https://example.com)' });
    expect(f.table().rows[1]).toEqual(['[Two](https://example.com)', '[One](https://example.com)']);
    expect(f.changes).toHaveBeenCalledTimes(2);
  });
  it('ignores empty values and permits insertion with no onInserted callback', () => {
    const f = setupTableGrid();
    f.update({ insertIntoActive: '' });
    expect(f.changes).not.toHaveBeenCalled();
    f.update({ insertIntoActive: 'picked' });
    expect(f.table().rows[0]).toEqual(['picked', '1 gp']);
  });
  it('preserves existing insert behavior in read-only mode', () => {
    const inserted = vi.fn();
    const f = setupTableGrid({ editable: false, onInserted: inserted });
    fireEvent.click(f.cell(0, 1));
    f.update({ insertIntoActive: 'picked' });
    expect(f.table().rows[0]).toEqual(['Rope', 'picked']);
    expect(inserted).toHaveBeenCalledTimes(1);
  });
  it('keeps an open dirty editor when inserting and later commits its draft normally', () => {
    const f = setupTableGrid();
    fireEvent.doubleClick(f.cell(0, 0));
    fireEvent.change(screen.getByRole('textbox', { name: 'A1' }), { target: { value: 'draft' } });
    f.update({ insertIntoActive: 'picked' });
    expect(f.table().rows[0]?.[0]).toBe('picked');
    expect(screen.getByRole('textbox', { name: 'A1' })).toHaveValue('draft');
    fireEvent.keyDown(screen.getByRole('textbox', { name: 'A1' }), { key: 'Enter' });
    expect(f.table().rows[0]?.[0]).toBe('draft');
    expect(f.changes).toHaveBeenCalledTimes(2);
  });
});
