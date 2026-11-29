import { fireEvent, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { copyFrom, pasteInto, sampleTable, setupTableGrid } from './tableGridTestSetup';
import { MAX_CELL, MAX_COLUMNS } from './table';

describe('table clipboard', () => {
  it('copies only the active cell, including raw Markdown in read-only mode', () => {
    const f = setupTableGrid({
      editable: false,
      table: { ...sampleTable, rows: [['**bold**', 'raw']] },
    });
    const first = copyFrom(f.grid());
    expect(first.event.defaultPrevented).toBe(true);
    expect(first.setData).toHaveBeenCalledExactlyOnceWith('text/plain', '**bold**');
    fireEvent.click(f.cell(0, 1));
    expect(copyFrom(f.grid()).setData).toHaveBeenCalledExactlyOnceWith('text/plain', 'raw');
    expect(f.changes).not.toHaveBeenCalled();
  });
  it('pastes a CRLF block at the selection, grows both axes and cleans cells', () => {
    const f = setupTableGrid();
    fireEvent.click(f.cell(1, 1));
    const result = pasteInto(f.grid(), 'a\u0000\tb\r\nc\td\r\n');
    expect(result.getData).toHaveBeenCalledWith('text/plain');
    expect(result.event.defaultPrevented).toBe(true);
    expect(f.table()).toEqual({
      columns: [
        { name: 'Item', width: 140 },
        { name: 'Price', width: 100 },
        { name: 'C', width: 140 },
      ],
      rows: [
        ['Rope', '1 gp', ''],
        ['Lantern', 'a', 'b'],
        ['', 'c', 'd'],
      ],
    });
    expect(f.cell(1, 1)).toHaveAttribute('aria-selected', 'true');
    expect(f.changes).toHaveBeenCalledTimes(1);
  });
  it('leaves empty clipboard and read-only paste to the browser', () => {
    const f = setupTableGrid();
    expect(pasteInto(f.grid(), '').event.defaultPrevented).toBe(false);
    f.update({ editable: false });
    const result = pasteInto(f.grid(), 'blocked');
    expect(result.getData).not.toHaveBeenCalled();
    expect(result.event.defaultPrevented).toBe(false);
    expect(f.changes).not.toHaveBeenCalled();
  });
  it('leaves editor copy and paste alone and does not commit the draft', () => {
    const f = setupTableGrid();
    fireEvent.doubleClick(f.cell(0, 0));
    const input = screen.getByRole('textbox', { name: 'A1' });
    fireEvent.change(input, { target: { value: 'dirty' } });
    const copied = copyFrom(input);
    const pasted = pasteInto(input, 'native clipboard');
    expect(copied.event.defaultPrevented).toBe(false);
    expect(copied.setData).not.toHaveBeenCalled();
    expect(pasted.event.defaultPrevented).toBe(false);
    expect(pasted.getData).not.toHaveBeenCalled();
    expect(input).toHaveValue('dirty');
    expect(f.changes).not.toHaveBeenCalled();
  });
  it('clips pasted columns and Unicode cell length through the existing helpers', () => {
    const f = setupTableGrid({
      table: {
        columns: Array.from({ length: MAX_COLUMNS }, (_, i) => ({ name: String(i), width: 140 })),
        rows: [Array<string>(MAX_COLUMNS).fill('')],
      },
    });
    fireEvent.click(f.cell(0, MAX_COLUMNS - 1));
    pasteInto(f.grid(), '😀'.repeat(MAX_CELL + 1) + '\toverflow');
    expect(f.table().columns).toHaveLength(MAX_COLUMNS);
    expect(f.table().rows[0]).toHaveLength(MAX_COLUMNS);
    expect(f.table().rows[0]?.[MAX_COLUMNS - 1]).toBe('😀'.repeat(MAX_CELL));
    expect(f.changes).toHaveBeenCalledTimes(1);
  });
});
