import { columnLetter } from './table';
import type { TableCellEditor } from './useTableCellEditor';
import { Markdown } from '@/shared/ui/Markdown';

interface Props {
  value: string;
  r: number;
  c: number;
  editable: boolean;
  editor: Pick<
    TableCellEditor,
    'active' | 'setActive' | 'editing' | 'setEditing' | 'commit' | 'onEditKey'
  >;
}

/** A cell editor opens focused with the caret after what is already typed. */
function focusAtEnd(input: HTMLTextAreaElement | null) {
  if (!input || document.activeElement === input) return;
  input.focus();
  input.setSelectionRange(input.value.length, input.value.length);
}

/** Cell text that should render as inline Markdown: a link, bold, italics or a code span. */
function hasMarkup(value: string): boolean {
  return value.includes('](') || value.includes('**') || value.includes('`');
}

export function TableCell({ value, r, c, editable, editor }: Props) {
  const { active, setActive, editing, setEditing, commit, onEditKey } = editor;
  const isActive = active.row === r && active.col === c;
  return (
    <td
      role="gridcell"
      aria-colindex={c + 1}
      aria-selected={isActive}
      className={value.startsWith('=') ? 'table-formula' : undefined}
      onClick={() => {
        if (editing !== null && !isActive) commit(0, 0);
        setActive({ row: r, col: c });
      }}
      onDoubleClick={() => {
        if (!editable) return;
        setActive({ row: r, col: c });
        setEditing(value);
      }}
    >
      {isActive && editing !== null ? (
        <textarea
          className="table-cell-input"
          aria-label={`${columnLetter(c)}${r + 1}`}
          ref={focusAtEnd}
          value={editing}
          onChange={(e) => {
            setEditing(e.target.value);
          }}
          onKeyDown={onEditKey}
          onBlur={() => {
            commit(0, 0);
          }}
        />
      ) : hasMarkup(value) ? (
        <span className="table-cell-markdown">
          <Markdown source={value} />
        </span>
      ) : (
        value
      )}
    </td>
  );
}
