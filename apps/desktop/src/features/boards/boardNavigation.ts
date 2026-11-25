import type { BoardLink } from '@/shared/ipc/client';

type LinkNavigation = {
  openMap: (id: string) => void;
  openJournal: (id: string) => void;
  openCharacter: (id: string) => void;
};
/** Callers decide target availability; this only dispatches the navigation. */
export function openBoardLink(target: BoardLink, navigation: LinkNavigation) {
  if (target.kind === 'map') navigation.openMap(target.id);
  else if (target.kind === 'journal') navigation.openJournal(target.id);
  else navigation.openCharacter(target.id);
}
