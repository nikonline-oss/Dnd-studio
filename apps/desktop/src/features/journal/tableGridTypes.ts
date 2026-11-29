import type { JournalTable } from '@/shared/ipc/client';

export interface Cell {
  row: number;
  col: number;
}

export interface TableGridProps {
  table: JournalTable;
  editable: boolean;
  onChange: (table: JournalTable) => void;
  /** A value to put into the selected cell (a link picked in the editor); cleared via `onInserted`. */
  insertIntoActive?: string | null;
  onInserted?: () => void;
}
