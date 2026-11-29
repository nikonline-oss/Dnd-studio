import type { TFunction } from 'i18next';
import type { BoardListTarget as Target } from './boardListTypes';
import type { BoardListController } from './useBoardListController';

interface Props {
  target: Target;
  controller: BoardListController;
  isGm: boolean;
  t: TFunction;
}
export function BoardListName({ target, controller, isGm, t }: Props) {
  const { editing, setEditing, commit, open } = controller;
  return editing?.target.kind === target.kind && editing.target.item.id === target.item.id ? (
    <input
      autoFocus
      aria-label={t(target.kind === 'board' ? 'boards.rename' : 'maps.rename')}
      value={editing.name}
      maxLength={200}
      onClick={(e) => {
        e.stopPropagation();
      }}
      onChange={(e) => {
        setEditing({ ...editing, name: e.target.value });
      }}
      onBlur={commit}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === 'Enter') commit();
        if (e.key === 'Escape') setEditing(null);
      }}
    />
  ) : (
    <span
      onClick={() => {
        open(target);
      }}
      className="board-nav-name"
      onDoubleClick={() => {
        if (isGm) setEditing({ target, name: target.item.name });
      }}
    >
      {target.item.name}
    </span>
  );
}
