import { fireEvent, screen, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { MAX_COLUMNS, MAX_ROWS } from './table';
import { sampleTable, setupTableGrid } from './tableGridTestSetup';

describe('table structure controls', () => {
  it('inserts a row after the selection and moves within the previous bounds', () => {
    const f = setupTableGrid();
    fireEvent.click(screen.getByRole('button', { name: 'Add row' }));
    expect(f.table().rows).toEqual([
      ['Rope', '1 gp'],
      ['', ''],
      ['Lantern', '5 gp'],
    ]);
    expect(f.cell(1, 0)).toHaveAttribute('aria-selected', 'true');
    fireEvent.click(f.cell(2, 1));
    fireEvent.click(screen.getByRole('button', { name: 'Add row' }));
    expect(f.table().rows[3]).toEqual(['', '']);
    expect(f.cell(2, 1)).toHaveAttribute('aria-selected', 'true');
  });
  it('creates the first row and prevents deleting the last column', () => {
    const f = setupTableGrid({ table: { columns: [{ name: 'Only', width: 140 }], rows: [] } });
    expect(screen.getByRole('button', { name: 'Delete row' })).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Delete column' })).toBeDisabled();
    fireEvent.click(screen.getByRole('button', { name: 'Delete column' }));
    expect(f.changes).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', { name: 'Add row' }));
    expect(f.table().rows).toEqual([['']]);
    expect(f.cell(0, 0)).toHaveAttribute('aria-selected', 'true');
    fireEvent.click(screen.getByRole('button', { name: 'Delete row' }));
    expect(f.table().rows).toEqual([]);
    expect(screen.getByRole('button', { name: 'Delete row' })).toBeDisabled();
  });
  it('inserts a named default-width column after the selection and selects it', () => {
    const f = setupTableGrid();
    fireEvent.click(screen.getByRole('button', { name: 'Add column' }));
    expect(f.table().columns).toEqual([
      { name: 'Item', width: 140 },
      { name: 'C', width: 140 },
      { name: 'Price', width: 100 },
    ]);
    expect(f.table().rows).toEqual([
      ['Rope', '', '1 gp'],
      ['Lantern', '', '5 gp'],
    ]);
    expect(f.cell(0, 1)).toHaveAttribute('aria-selected', 'true');
  });
  it('deletes the active row and column and clamps selection', () => {
    const f = setupTableGrid();
    fireEvent.click(f.cell(1, 1));
    fireEvent.click(screen.getByRole('button', { name: 'Delete row' }));
    expect(f.table().rows).toEqual([['Rope', '1 gp']]);
    expect(f.cell(0, 1)).toHaveAttribute('aria-selected', 'true');
    fireEvent.click(screen.getByRole('button', { name: 'Delete column' }));
    expect(f.table().columns).toEqual([sampleTable.columns[0]]);
    expect(f.table().rows).toEqual([['Rope']]);
    expect(f.cell(0, 0)).toHaveAttribute('aria-selected', 'true');
  });
  it('renames one column with the existing maxLength and leaves cells and widths intact', () => {
    const f = setupTableGrid();
    const name = screen.getByRole('textbox', { name: 'Name of column B' });
    expect(name).toHaveAttribute('maxlength', '200');
    fireEvent.change(name, { target: { value: 'Cost' } });
    expect(f.table().columns).toEqual([
      { name: 'Item', width: 140 },
      { name: 'Cost', width: 100 },
    ]);
    expect(f.table().rows).toBe(sampleTable.rows);
    f.update({ editable: false });
    expect(screen.getAllByRole('columnheader')[1]).toHaveTextContent('BCost');
  });
  it('disables adding rows and columns at the shared limits', () => {
    // Only one dimension is large at a time; avoid rendering 320,000 cells.
    const f = setupTableGrid({
      table: {
        columns: [{ name: 'A', width: 140 }],
        rows: Array.from({ length: MAX_ROWS }, () => ['']),
      },
    });
    const toolbar = within(f.container.querySelector('[role=toolbar]') ?? f.container);
    expect(toolbar.getByRole('button', { name: 'Add row' })).toBeDisabled();
    fireEvent.click(toolbar.getByRole('button', { name: 'Add row' }));
    f.update({
      table: {
        columns: Array.from({ length: MAX_COLUMNS }, (_, i) => ({ name: String(i), width: 140 })),
        rows: [],
      },
    });
    expect(toolbar.getByRole('button', { name: 'Add column' })).toBeDisabled();
    fireEvent.click(toolbar.getByRole('button', { name: 'Add column' }));
    expect(f.changes).not.toHaveBeenCalled();
  }, 30_000);
});
