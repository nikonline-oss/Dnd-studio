import { createEvent, fireEvent, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { sampleTable, setupTableGrid } from './tableGridTestSetup';

describe('table cell selection and editing', () => {
  it('keeps grid roles, addresses, formula class and inline Markdown', () => {
    const f = setupTableGrid({
      table: {
        ...sampleTable,
        rows: [
          ['=1+2', '**bold**'],
          ['`code`', '*literal*'],
        ],
      },
    });
    expect(f.grid()).toHaveAttribute('aria-rowcount', '3');
    expect(f.grid()).toHaveAttribute('aria-colcount', '2');
    expect(f.cell(0, 0)).toHaveClass('table-formula');
    expect(f.cell(0, 0)).toHaveAttribute('aria-selected', 'true');
    expect(f.cell(0, 1).querySelector('strong')).toHaveTextContent('bold');
    expect(f.cell(1, 0).querySelector('code')).toHaveTextContent('code');
    expect(f.cell(1, 1)).toHaveTextContent('*literal*');
    expect(f.container.querySelector('tbody tr:last-child')).toHaveAttribute('aria-rowindex', '3');
  });
  it.each(['Enter', 'F2', 'double click'])(
    'opens existing content using %s with focus and caret at end',
    (key) => {
      const f = setupTableGrid();
      fireEvent.click(f.cell(0, 1));
      if (key === 'double click') fireEvent.doubleClick(f.cell(0, 1));
      else fireEvent.keyDown(f.grid(), { key });
      const input = screen.getByRole('textbox', { name: 'B1' });
      if (!(input instanceof HTMLTextAreaElement)) throw Error('missing cell editor');
      expect(input).toHaveValue('1 gp');
      expect(input).toHaveFocus();
      expect(input.selectionStart).toBe(4);
      expect(input.selectionEnd).toBe(4);
      expect(f.changes).not.toHaveBeenCalled();
    },
  );
  it('navigates and clamps arrows and Tab at the old row and column bounds', () => {
    const f = setupTableGrid();
    for (const key of ['ArrowLeft', 'ArrowUp']) fireEvent.keyDown(f.grid(), { key });
    expect(f.cell(0, 0)).toHaveAttribute('aria-selected', 'true');
    for (const key of ['ArrowRight', 'ArrowDown', 'ArrowRight', 'ArrowDown', 'Tab'])
      fireEvent.keyDown(f.grid(), { key });
    expect(f.cell(1, 1)).toHaveAttribute('aria-selected', 'true');
    fireEvent.keyDown(f.grid(), { key: 'Tab', shiftKey: true });
    expect(f.cell(1, 0)).toHaveAttribute('aria-selected', 'true');
    expect(f.changes).not.toHaveBeenCalled();
  });
  it.each(['Enter', 'Tab', 'Shift+Tab'])(
    'commits once on %s and moves selection without a blur rewrite',
    async (key) => {
      const f = setupTableGrid();
      fireEvent.doubleClick(f.cell(0, 1));
      const input = screen.getByRole('textbox', { name: 'B1' });
      await userEvent.clear(input);
      await userEvent.type(input, 'new');
      await userEvent.keyboard(key === 'Shift+Tab' ? '{Shift>}{Tab}{/Shift}' : `{${key}}`);
      expect(f.changes).toHaveBeenCalledTimes(1);
      expect(f.table().rows).toEqual([
        ['Rope', 'new'],
        ['Lantern', '5 gp'],
      ]);
      expect(f.cell(key === 'Enter' ? 1 : 0, key === 'Shift+Tab' ? 0 : 1)).toHaveAttribute(
        'aria-selected',
        'true',
      );
      expect(f.grid()).toHaveFocus();
      expect(screen.queryByRole('textbox', { name: 'B1' })).not.toBeInTheDocument();
    },
  );
  it('Escape discards dirty text even when focus triggers blur', async () => {
    const f = setupTableGrid();
    fireEvent.doubleClick(f.cell(0, 0));
    await userEvent.type(screen.getByRole('textbox', { name: 'A1' }), ' discarded');
    await userEvent.keyboard('{Escape}');
    expect(f.grid()).toHaveFocus();
    expect(f.cell(0, 0)).toHaveTextContent('Rope');
    expect(f.changes).not.toHaveBeenCalled();
  });
  it('unchanged commit emits nothing, while blur commits dirty text and click selects another cell', async () => {
    const f = setupTableGrid();
    fireEvent.doubleClick(f.cell(0, 0));
    await userEvent.keyboard('{Enter}');
    expect(f.changes).not.toHaveBeenCalled();
    fireEvent.doubleClick(f.cell(0, 0));
    await userEvent.type(screen.getByRole('textbox', { name: 'A1' }), '!');
    await userEvent.click(f.cell(1, 1));
    expect(f.table().rows[0]?.[0]).toBe('Rope!');
    expect(f.cell(1, 1)).toHaveAttribute('aria-selected', 'true');
    expect(f.changes).toHaveBeenCalledTimes(1);
  });
  it('printable input replaces the cell, modifier shortcuts do not open an editor', () => {
    const f = setupTableGrid();
    for (const modifier of ['ctrlKey', 'metaKey', 'altKey'])
      fireEvent.keyDown(f.grid(), { key: 'x', [modifier]: true });
    expect(screen.queryByRole('textbox', { name: 'A1' })).not.toBeInTheDocument();
    fireEvent.keyDown(f.grid(), { key: 'x' });
    expect(screen.getByRole('textbox', { name: 'A1' })).toHaveValue('x');
    fireEvent.keyDown(screen.getByRole('textbox', { name: 'A1' }), { key: 'Enter' });
    expect(f.table().rows[0]?.[0]).toBe('x');
  });
  it('Shift+Enter stays in the editor and ordinary editor keys do not navigate the grid', () => {
    const f = setupTableGrid();
    fireEvent.doubleClick(f.cell(0, 0));
    const input = screen.getByRole('textbox', { name: 'A1' });
    const event = createEvent.keyDown(input, { key: 'Enter', shiftKey: true });
    fireEvent(input, event);
    fireEvent.keyDown(input, { key: 'ArrowRight' });
    expect(event.defaultPrevented).toBe(false);
    expect(input).toHaveFocus();
    expect(f.cell(0, 0)).toHaveAttribute('aria-selected', 'true');
    expect(f.changes).not.toHaveBeenCalled();
  });
  it.each(['Delete', 'Backspace'])('%s clears only a nonempty active cell', (key) => {
    const f = setupTableGrid();
    fireEvent.keyDown(f.grid(), { key });
    fireEvent.keyDown(f.grid(), { key });
    expect(f.table().rows[0]).toEqual(['', '1 gp']);
    expect(f.changes).toHaveBeenCalledTimes(1);
  });
  it('read-only cells navigate but cannot enter, delete, type, rename or resize', () => {
    const f = setupTableGrid({ editable: false });
    fireEvent.keyDown(f.grid(), { key: 'ArrowRight' });
    for (const key of ['Enter', 'F2', 'Delete', 'Backspace', 'x'])
      fireEvent.keyDown(f.grid(), { key });
    fireEvent.doubleClick(f.cell(0, 1));
    expect(f.cell(0, 1)).toHaveAttribute('aria-selected', 'true');
    expect(screen.queryByRole('textbox')).not.toBeInTheDocument();
    expect(screen.queryByRole('toolbar')).not.toBeInTheDocument();
    expect(screen.queryByRole('separator')).not.toBeInTheDocument();
    expect(f.changes).not.toHaveBeenCalled();
  });
  it('empty tables keep headers and ignore editing and navigation keys', () => {
    const f = setupTableGrid({ table: { ...sampleTable, rows: [] } });
    for (const key of ['Enter', 'F2', 'x', 'Delete', 'Tab', 'ArrowDown'])
      fireEvent.keyDown(f.grid(), { key });
    expect(f.grid()).toHaveAttribute('aria-rowcount', '1');
    expect(f.cells()).toHaveLength(0);
    expect(screen.queryByRole('textbox', { name: 'A1' })).not.toBeInTheDocument();
    expect(f.changes).not.toHaveBeenCalled();
  });
  it('preserves active cell and dirty text on new table props and commits into the fresh table', () => {
    const f = setupTableGrid();
    fireEvent.doubleClick(f.cell(1, 1));
    fireEvent.change(screen.getByRole('textbox', { name: 'B2' }), { target: { value: 'draft' } });
    f.update({
      table: {
        ...sampleTable,
        rows: [
          ['server', 'remote'],
          ['new', 'version'],
        ],
      },
    });
    expect(screen.getByRole('textbox', { name: 'B2' })).toHaveValue('draft');
    fireEvent.keyDown(screen.getByRole('textbox', { name: 'B2' }), { key: 'Tab', shiftKey: true });
    expect(f.table().rows).toEqual([
      ['server', 'remote'],
      ['new', 'draft'],
    ]);
    expect(f.cell(1, 0)).toHaveAttribute('aria-selected', 'true');
  });
});
