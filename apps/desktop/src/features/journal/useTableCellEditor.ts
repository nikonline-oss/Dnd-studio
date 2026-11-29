import { useRef, useState, type ClipboardEvent, type KeyboardEvent } from 'react';
import { parseClipboard, pasteBlock, setCell } from './table';
import type { Cell, TableGridProps } from './tableGridTypes';

/** Local cell selection, draft and keyboard/clipboard handling; table operations stay in table.ts. */
export function useTableCellEditor({ table, editable, onChange }: TableGridProps) {
  const [active, setActive] = useState<Cell>({ row: 0, col: 0 });
  /** The text being typed into the active cell; `null` while not editing. */
  const [editing, setEditingState] = useState<string | null>(null);
  /** The same, readable in handlers of an older render (blur runs after Escape or Enter). */
  const editingRef = useRef<string | null>(null);
  const setEditing = (value: string | null) => {
    editingRef.current = value;
    setEditingState(value);
  };
  const grid = useRef<HTMLDivElement>(null);
  const rows = table.rows.length;
  const cols = table.columns.length;
  const at = (cell: Cell) => table.rows[cell.row]?.[cell.col] ?? '';
  const clamp = (cell: Cell): Cell => ({
    row: Math.max(0, Math.min(rows - 1, cell.row)),
    col: Math.max(0, Math.min(cols - 1, cell.col)),
  });
  const move = (dRow: number, dCol: number) => {
    setActive((a) => clamp({ row: a.row + dRow, col: a.col + dCol }));
  };
  const focusGrid = () => {
    grid.current?.focus();
  };

  const commit = (dRow: number, dCol: number) => {
    const value = editingRef.current;
    if (value === null) return;
    if (value !== at(active)) onChange(setCell(table, active.row, active.col, value));
    setEditing(null);
    move(dRow, dCol);
    focusGrid();
  };

  const onGridKey = (e: KeyboardEvent<HTMLDivElement>) => {
    if (editing !== null || rows === 0) return;
    const step: Record<string, [number, number]> = {
      ArrowUp: [-1, 0],
      ArrowDown: [1, 0],
      ArrowLeft: [0, -1],
      ArrowRight: [0, 1],
      Tab: [0, e.shiftKey ? -1 : 1],
    };
    const delta = step[e.key];
    if (delta) {
      e.preventDefault();
      move(...delta);
      return;
    }
    if (!editable) return;
    if (e.key === 'Enter' || e.key === 'F2') {
      e.preventDefault();
      setEditing(at(active));
    } else if (e.key === 'Delete' || e.key === 'Backspace') {
      e.preventDefault();
      if (at(active) !== '') onChange(setCell(table, active.row, active.col, ''));
    } else if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
      // Typing over a cell replaces it, as in a spreadsheet.
      e.preventDefault();
      setEditing(e.key);
    }
  };

  const onEditKey = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      commit(1, 0);
    } else if (e.key === 'Tab') {
      e.preventDefault();
      commit(0, e.shiftKey ? -1 : 1);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      setEditing(null);
      focusGrid();
    }
  };

  const onPaste = (e: ClipboardEvent<HTMLDivElement>) => {
    if (!editable || editing !== null) return;
    const text = e.clipboardData.getData('text/plain');
    if (!text) return;
    e.preventDefault();
    onChange(pasteBlock(table, active.row, active.col, parseClipboard(text)));
  };
  const onCopy = (e: ClipboardEvent<HTMLDivElement>) => {
    if (editing !== null) return;
    e.preventDefault();
    e.clipboardData.setData('text/plain', at(active));
  };

  return {
    active,
    setActive,
    editing,
    setEditing,
    grid,
    rows,
    cols,
    move,
    commit,
    onGridKey,
    onEditKey,
    onPaste,
    onCopy,
  };
}

export type TableCellEditor = ReturnType<typeof useTableCellEditor>;
