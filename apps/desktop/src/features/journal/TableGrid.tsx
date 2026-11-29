import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { setCell } from './table';
import { TableToolbar } from './TableToolbar';
import { TableColumns } from './TableColumns';
import { TableRow } from './TableRow';
import { useTableCellEditor } from './useTableCellEditor';
import { useTableColumnResize } from './useTableColumnResize';
import type { TableGridProps } from './tableGridTypes';

/**
 * A journal table as a spreadsheet grid (ADR-0026): click a cell to select it, type or press Enter
 * (or double-click) to edit; Enter/Tab move on, Escape cancels, arrows move the selection, Delete
 * clears, and a block copied from Excel pastes in at the selection. Column names are edited in the
 * header; its right edge resizes the column. Cells are stored as typed (formulas come later).
 */
export function TableGrid({
  table,
  editable,
  onChange,
  insertIntoActive,
  onInserted,
}: TableGridProps) {
  const { t } = useTranslation();
  const editor = useTableCellEditor({ table, editable, onChange });
  const resize = useTableColumnResize({ table, onChange });
  const { active, grid, rows, cols, onGridKey, onPaste, onCopy } = editor;

  // A link picked in the editor lands in the cell the table is on, not in the first one.
  useEffect(() => {
    if (!insertIntoActive) return;
    onChange(setCell(table, active.row, active.col, insertIntoActive));
    onInserted?.();
    // `table` and `active` are read on purpose only when a value arrives.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [insertIntoActive]);

  return (
    <div className="table-entry">
      {editable && <TableToolbar table={table} onChange={onChange} editor={editor} t={t} />}
      <div
        ref={grid}
        className="table-grid"
        role="grid"
        aria-label={t('table.grid')}
        aria-rowcount={rows + 1}
        aria-colcount={cols}
        tabIndex={0}
        onKeyDown={onGridKey}
        onPaste={onPaste}
        onCopy={onCopy}
      >
        <table>
          <TableColumns
            table={table}
            editable={editable}
            onChange={onChange}
            resize={resize}
            t={t}
          />
          <tbody>
            {table.rows.map((row, r) => (
              <TableRow key={r} row={row} r={r} editable={editable} editor={editor} />
            ))}
          </tbody>
        </table>
        {rows === 0 && <p className="muted">{t('table.empty')}</p>}
      </div>
    </div>
  );
}
