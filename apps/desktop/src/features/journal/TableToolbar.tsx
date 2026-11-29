import type { TFunction } from 'i18next';
import { deleteColumn, deleteRow, insertColumn, insertRow, MAX_COLUMNS, MAX_ROWS } from './table';
import type { TableGridProps } from './tableGridTypes';
import type { TableCellEditor } from './useTableCellEditor';

interface Props extends Pick<TableGridProps, 'table' | 'onChange'> {
  editor: Pick<TableCellEditor, 'active' | 'setActive' | 'move' | 'rows' | 'cols'>;
  t: TFunction;
}

export function TableToolbar({ table, onChange, editor, t }: Props) {
  const { active, setActive, move, rows, cols } = editor;
  return (
    <div className="table-toolbar" role="toolbar" aria-label={t('table.toolbar')}>
      <button
        type="button"
        disabled={rows >= MAX_ROWS}
        onClick={() => {
          onChange(insertRow(table, rows === 0 ? 0 : active.row + 1));
          if (rows > 0) move(1, 0);
        }}
      >
        {t('table.addRow')}
      </button>
      <button
        type="button"
        disabled={cols >= MAX_COLUMNS}
        onClick={() => {
          onChange(insertColumn(table, active.col + 1));
          move(0, 1);
        }}
      >
        {t('table.addColumn')}
      </button>
      <button
        type="button"
        disabled={rows === 0}
        onClick={() => {
          onChange(deleteRow(table, active.row));
          setActive((a) => ({ row: Math.max(0, Math.min(rows - 2, a.row)), col: a.col }));
        }}
      >
        {t('table.deleteRow')}
      </button>
      <button
        type="button"
        disabled={cols <= 1}
        onClick={() => {
          onChange(deleteColumn(table, active.col));
          setActive((a) => ({ row: a.row, col: Math.max(0, Math.min(cols - 2, a.col)) }));
        }}
      >
        {t('table.deleteColumn')}
      </button>
    </div>
  );
}
