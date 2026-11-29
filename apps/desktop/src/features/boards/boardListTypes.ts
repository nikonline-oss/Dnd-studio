import type { BoardDto, MapDto } from '@/shared/ipc/client';
import type { useSelection } from '@/shared/state/selection';
export type BoardListTarget = { kind: 'board'; item: BoardDto } | { kind: 'map'; item: MapDto };
export type BoardListEditing = { target: BoardListTarget; name: string };
export type BoardListNavigation = Pick<
  ReturnType<typeof useSelection.getState>,
  'openBoard' | 'openMap'
>;
export type BoardListActive = ReturnType<typeof useSelection.getState>['active'];
