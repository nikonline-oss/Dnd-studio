import type { MouseEvent } from 'react';
import type { MediaTarget } from '@/shared/game/mediaRenameRequest';
import type { useSelection } from '@/shared/state/selection';

export type Target = MediaTarget | null;

export interface MediaEdit {
  kind: 'rename' | 'move' | 'create' | 'createPlaylist' | 'delete';
  target: Target;
  parent: string | null;
}

export type MediaContext = (event: MouseEvent, target: Target) => void;

export type OpenMedia = ReturnType<typeof useSelection.getState>['openMedia'];
