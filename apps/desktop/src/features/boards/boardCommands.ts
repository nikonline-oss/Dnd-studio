import type { IntentRequest, useSubmitIntent } from '@/shared/game/useGame';
import type { BoardEdgeDto, BoardNodeDto, BoardVisibility } from '@/shared/ipc/client';
import { uuidv7 } from '@/shared/ipc/uuid';
import { U, type Point, type Size } from './boardTypes';

export type BoardSubmit = ReturnType<typeof useSubmitIntent>;
/** Shared payload only: selection and navigation remain with each creation workflow. */
export function newBoardNodeRequest(
  boardId: string,
  id: string,
  content: BoardNodeDto['content'],
  at: Point,
  size: Size,
): IntentRequest {
  return {
    intent: {
      kind: 'create_board_node',
      id,
      board_id: boardId,
      content,
      x: at.x - (size.w * U) / 2,
      y: at.y - (size.h * U) / 2,
      width: size.w * U,
      height: size.h * U,
      visibility: 'gm',
    },
  };
}

export function boardCommands(submit: BoardSubmit, boardId: string) {
  const updateNode = (
    node: BoardNodeDto,
    patch: {
      content?: BoardNodeDto['content'];
      width?: number;
      height?: number;
      visibility?: BoardVisibility;
    },
  ) => {
    submit.mutate({
      intent: {
        kind: 'update_board_node',
        id: node.id,
        content: patch.content ?? null,
        width: patch.width ?? null,
        height: patch.height ?? null,
        visibility: patch.visibility ?? null,
      },
      expectedVersion: node.version,
    });
  };
  const connect = (from: string, to: string) => {
    submit.mutate({
      intent: {
        kind: 'create_board_edge',
        id: uuidv7(),
        board_id: boardId,
        from,
        to,
        label: '',
        directed: true,
        visibility: 'gm',
      },
    });
  };
  const setNodeVisibility = (node: BoardNodeDto, visibility: BoardVisibility) => {
    updateNode(node, { visibility });
  };
  const updateEdge = (
    edge: BoardEdgeDto,
    patch: { label?: string; directed?: boolean; visibility?: BoardVisibility },
  ) => {
    submit.mutate({
      intent: {
        kind: 'update_board_edge',
        id: edge.id,
        label: patch.label ?? null,
        directed: patch.directed ?? null,
        visibility: patch.visibility ?? null,
      },
      expectedVersion: edge.version,
    });
  };
  const moveNode = (id: string, at: Point) => {
    submit.mutate({
      intent: { kind: 'move_board_node', id, x: Math.round(at.x * U), y: Math.round(at.y * U) },
    });
  };
  return { updateNode, setNodeVisibility, updateEdge, connect, moveNode };
}

export type BoardCommands = ReturnType<typeof boardCommands>;
