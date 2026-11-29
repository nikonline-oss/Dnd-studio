import { TableCell } from './TableCell';
import type { TableCellEditor } from './useTableCellEditor';

interface Props {
  row: string[];
  r: number;
  editable: boolean;
  editor: TableCellEditor;
}

export function TableRow({ row, r, editable, editor }: Props) {
  return (
    <tr role="row" aria-rowindex={r + 2}>
      <th scope="row" className="table-row-head">
        {r + 1}
      </th>
      {row.map((value, c) => (
        <TableCell key={c} value={value} r={r} c={c} editable={editable} editor={editor} />
      ))}
    </tr>
  );
}
