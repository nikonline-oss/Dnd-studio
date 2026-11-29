import { createEvent, fireEvent, render, screen } from '@testing-library/react';
import { vi } from 'vitest';
import { TableGrid } from './TableGrid';
import type { ComponentProps } from 'react';
import type { JournalTable } from '@/shared/ipc/client';

export const sampleTable: JournalTable = {
  columns: [
    { name: 'Item', width: 140 },
    { name: 'Price', width: 100 },
  ],
  rows: [
    ['Rope', '1 gp'],
    ['Lantern', '5 gp'],
  ],
};
type Options = Partial<Omit<ComponentProps<typeof TableGrid>, 'onChange'>>;

/** A controlled parent: accept emitted tables, or replace props without remounting the grid. */
export function setupTableGrid(options: Options = {}) {
  let props = { table: sampleTable, editable: true, ...options };
  const changes = vi.fn((table: JournalTable) => {
    props = { ...props, table };
    view.rerender(element());
  });
  const element = () => <TableGrid {...props} onChange={changes} />;
  const view = render(element());
  return {
    ...view,
    changes,
    table: () => props.table,
    grid: () => screen.getByRole('grid', { name: 'Table cells' }),
    cells: () => screen.queryAllByRole('gridcell'),
    cell: (row: number, col: number) => {
      const cell = screen.getAllByRole('gridcell')[row * props.table.columns.length + col];
      if (!cell) throw Error('missing cell');
      return cell;
    },
    update: (patch: Options) => {
      props = { ...props, ...patch };
      view.rerender(element());
    },
  };
}

export function pasteInto(grid: HTMLElement, text: string) {
  const getData = vi.fn(() => text);
  const event = createEvent.paste(grid, { clipboardData: { getData } });
  fireEvent(grid, event);
  return { event, getData };
}

export function copyFrom(grid: HTMLElement) {
  const setData = vi.fn();
  const event = createEvent.copy(grid, { clipboardData: { setData } });
  fireEvent(grid, event);
  return { event, setData };
}
