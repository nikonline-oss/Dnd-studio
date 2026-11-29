import type { BoardDto, MapDto, BoardNodeDto } from '@/shared/ipc/client';
/** Preserve source map order and stable board ties; repeated links only establish membership. */
export function boardListGroups(
  boards: readonly BoardDto[],
  maps: readonly MapDto[],
  nodes: readonly BoardNodeDto[],
) {
  const boardIds = new Set(boards.map((board) => board.id));
  const mapIdsByBoard = new Map<string, Set<string>>();
  for (const node of nodes) {
    if (
      !boardIds.has(node.board_id) ||
      node.content.type !== 'link' ||
      node.content.target.kind !== 'map'
    )
      continue;
    let ids = mapIdsByBoard.get(node.board_id);
    if (!ids) {
      ids = new Set();
      mapIdsByBoard.set(node.board_id, ids);
    }
    ids.add(node.content.target.id);
  }
  return [...boards]
    .sort((a, b) => a.sort_order - b.sort_order)
    .map((board) => ({
      board,
      maps: maps.filter((map) => mapIdsByBoard.get(board.id)?.has(map.id)),
    }));
}
