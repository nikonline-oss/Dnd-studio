import type { TFunction } from 'i18next';
import type { MenuItem } from '@/shared/ui/Menu';
import type { useSubmitIntent } from '@/shared/game/useGame';
import type { BoardListController } from './useBoardListController';

interface Context {
  controller: BoardListController;
  isGm: boolean;
  submit: Pick<ReturnType<typeof useSubmitIntent>, 'isPending'>;
  t: TFunction;
}
export function boardListMenu({ controller, isGm, submit, t }: Context) {
  const { menu, expanded, open, toggle, setEditing, update, setDeleting, add } = controller;
  const items: MenuItem[] = [];
  if (menu?.target) {
    const target = menu.target;
    items.push({
      label: t('boards.open', { defaultValue: 'Open' }),
      onSelect: () => {
        open(target);
      },
    });
    if (target.kind === 'board')
      items.push({
        label: t(expanded.has(target.item.id) ? 'boards.collapseMaps' : 'boards.expandMaps', {
          name: target.item.name,
        }),
        onSelect: () => {
          toggle(target.item.id);
        },
      });
    if (isGm)
      items.push(
        {
          label: t(target.kind === 'board' ? 'boards.rename' : 'maps.rename'),
          disabled: submit.isPending,
          onSelect: () => {
            setEditing({ target, name: target.item.name });
          },
        },
        {
          label: t(target.item.visible_to_players ? 'boards.hidePlayers' : 'boards.showPlayers', {
            defaultValue: target.item.visible_to_players ? 'Hide from players' : 'Show to players',
          }),
          disabled: submit.isPending,
          onSelect: () => {
            update(target, { visible_to_players: !target.item.visible_to_players });
          },
        },
        {
          label: t(target.kind === 'board' ? 'boards.delete' : 'maps.delete'),
          disabled: submit.isPending,
          onSelect: () => {
            setDeleting(target);
          },
        },
      );
  }
  if (isGm) items.push({ label: t('boards.add'), disabled: submit.isPending, onSelect: add });

  return items;
}
