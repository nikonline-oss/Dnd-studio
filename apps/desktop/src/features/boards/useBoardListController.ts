import { useState, type MouseEvent } from 'react';
import type { TFunction } from 'i18next';
import type { BoardDto } from '@/shared/ipc/client';
import type { useSubmitIntent } from '@/shared/game/useGame';
import { mapUpdateRequest } from '@/shared/game/mapUpdateRequest';
import { uuidv7 } from '@/shared/ipc/uuid';
import type {
  BoardListTarget as Target,
  BoardListEditing,
  BoardListNavigation,
} from './boardListTypes';

interface Context extends BoardListNavigation {
  boards: readonly BoardDto[];
  submit: ReturnType<typeof useSubmitIntent>;
  t: TFunction;
}
export function useBoardListController({ boards, submit, t, openBoard, openMap }: Context) {
  const [expanded, setExpanded] = useState<Set<string>>(() => new Set());
  const [menu, setMenu] = useState<{ x: number; y: number; target: Target | null } | null>(null);
  const [editing, setEditing] = useState<BoardListEditing | null>(null);
  const [deleting, setDeleting] = useState<Target | null>(null);
  const toggle = (id: string) => {
    setExpanded((current) => {
      const next = new Set(current);
      if (!next.delete(id)) next.add(id);
      return next;
    });
  };
  const add = () => {
    const id = uuidv7();
    submit.mutate(
      { intent: { kind: 'create_board', id, name: `${t('boards.newName')} ${boards.length + 1}` } },
      {
        onSuccess: () => {
          openBoard(id);
        },
      },
    );
  };
  const open = (target: Target) => {
    if (target.kind === 'board') openBoard(target.item.id);
    else openMap(target.item.id);
  };
  const update = (target: Target, patch: { name?: string; visible_to_players?: boolean }) => {
    const common = {
      id: target.item.id,
      name: patch.name ?? null,
      visible_to_players: patch.visible_to_players ?? null,
    };
    submit.mutate(
      target.kind === 'board'
        ? { intent: { kind: 'update_board', ...common }, expectedVersion: target.item.version }
        : mapUpdateRequest(target.item, {
            name: common.name,
            visible_to_players: common.visible_to_players,
          }),
    );
  };
  const context = (e: MouseEvent, target: Target | null) => {
    e.preventDefault();
    e.stopPropagation();
    setMenu({ x: e.clientX, y: e.clientY, target });
  };
  const commit = () => {
    if (!editing) return;
    const name = editing.name.trim();
    if (name && name !== editing.target.item.name) update(editing.target, { name });
    setEditing(null);
  };

  const confirmDelete = (target: Target) => {
    submit.mutate({
      intent:
        target.kind === 'board'
          ? { kind: 'delete_board', id: target.item.id }
          : { kind: 'delete_map', id: target.item.id },
      expectedVersion: target.item.version,
    });
    setDeleting(null);
  };
  return {
    expanded,
    menu,
    editing,
    deleting,
    setMenu,
    setEditing,
    setDeleting,
    toggle,
    add,
    open,
    update,
    context,
    commit,
    confirmDelete,
    openBoard,
    openMap,
  };
}
export type BoardListController = ReturnType<typeof useBoardListController>;
