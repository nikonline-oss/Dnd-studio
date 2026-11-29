import type { TFunction } from 'i18next';
import { columnLetter, renameColumn } from './table';
import type { TableGridProps } from './tableGridTypes';
import type { TableColumnResize } from './useTableColumnResize';

interface Props extends Pick<TableGridProps, 'table' | 'editable' | 'onChange'> {
  resize: TableColumnResize;
  t: TFunction;
}

export function TableColumns({ table, editable, onChange, resize, t }: Props) {
  const { startResize, onResizeMove, endResize, widthOf } = resize;
  return (
    <>
      <colgroup>
        <col className="table-row-head" />
        {table.columns.map((_, i) => (
          <col key={i} style={{ width: widthOf(i) }} />
        ))}
      </colgroup>
      <thead>
        <tr role="row">
          <th className="table-corner" aria-hidden />
          {table.columns.map((c, i) => (
            <th key={i} role="columnheader" scope="col" aria-colindex={i + 1}>
              <span className="table-letter">{columnLetter(i)}</span>
              {editable ? (
                <input
                  className="table-column-name"
                  aria-label={t('table.columnName', { letter: columnLetter(i) })}
                  value={c.name}
                  maxLength={200}
                  onChange={(e) => {
                    onChange(renameColumn(table, i, e.target.value));
                  }}
                />
              ) : (
                <span className="table-column-name">{c.name}</span>
              )}
              {editable && (
                <span
                  className="table-resize"
                  role="separator"
                  aria-orientation="vertical"
                  aria-label={t('table.resize', { letter: columnLetter(i) })}
                  onPointerDown={(e) => {
                    startResize(e, i);
                  }}
                  onPointerMove={onResizeMove}
                  onPointerUp={endResize}
                  onPointerCancel={endResize}
                />
              )}
            </th>
          ))}
        </tr>
      </thead>
    </>
  );
}
