import type { TFunction } from 'i18next';
import type { MapDto } from '@/shared/ipc/client';
import { Icon } from '@/shared/ui/Icon';
import type { BoardListTarget as Target, BoardListActive } from './boardListTypes';
import type { BoardListController } from './useBoardListController';
import { BoardListName } from './BoardListName';

interface Props {
  map: MapDto;
  active: BoardListActive;
  controller: BoardListController;
  isGm: boolean;
  t: TFunction;
}
export function BoardListMapRow({ map, active, controller, isGm, t }: Props) {
  const { editing, context, openMap } = controller;
  const child: Target = { kind: 'map', item: map };
  return (
    <li
      key={map.id}
      className="board-nav-row board-nav-map"
      aria-current={active?.kind === 'map' && active.id === map.id}
      onContextMenu={(e) => {
        context(e, child);
      }}
    >
      <button
        type="button"
        className="board-nav-open"
        aria-label={map.name}
        onClick={() => {
          openMap(map.id);
        }}
      >
        <Icon name="map" />
        {editing?.target.item.id !== map.id && <span className="board-nav-name">{map.name}</span>}
      </button>
      {editing?.target.item.id === map.id && (
        <BoardListName target={child} controller={controller} isGm={isGm} t={t} />
      )}
      <button
        type="button"
        className="board-nav-more"
        aria-label={t('boards.commands', {
          defaultValue: 'Commands for {{name}}',
          name: map.name,
        })}
        onClick={(e) => {
          context(e, child);
        }}
      >
        ⋯
      </button>
    </li>
  );
}
