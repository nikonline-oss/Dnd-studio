import type { TFunction } from 'i18next';
import type { BoardDto, MapDto } from '@/shared/ipc/client';
import { Icon } from '@/shared/ui/Icon';
import type { BoardListTarget as Target, BoardListActive } from './boardListTypes';
import type { BoardListController } from './useBoardListController';
import { BoardListName } from './BoardListName';
import { BoardListMapRow } from './BoardListMapRow';

interface Props {
  board: BoardDto;
  maps: readonly MapDto[];
  active: BoardListActive;
  controller: BoardListController;
  isGm: boolean;
  t: TFunction;
}
export function BoardListGroup({ board, maps: children, active, controller, isGm, t }: Props) {
  const { expanded, toggle, context, openBoard } = controller;
  const target: Target = { kind: 'board', item: board };
  return (
    <li
      key={board.id}
      className="board-tree-group"
      onContextMenu={(e) => {
        context(e, target);
      }}
    >
      <div
        className="board-nav-row"
        aria-current={active?.kind === 'board' && active.id === board.id}
      >
        <button
          className="board-nav-expand"
          type="button"
          aria-expanded={expanded.has(board.id)}
          aria-label={t(expanded.has(board.id) ? 'boards.collapseMaps' : 'boards.expandMaps', {
            name: board.name,
          })}
          onClick={() => {
            toggle(board.id);
          }}
        >
          <Icon name="chevron" />
        </button>
        <div className="board-nav-content">
          <button
            type="button"
            className="board-nav-open"
            aria-label={board.name}
            onClick={() => {
              openBoard(board.id);
            }}
          >
            <Icon name="board" />
          </button>
          <BoardListName target={target} controller={controller} isGm={isGm} t={t} />
        </div>
        <span className="board-nav-count">{children.length}</span>
        <Icon name={board.visible_to_players ? 'eye' : 'eyeOff'} className="board-nav-visibility" />
        <button
          type="button"
          className="board-nav-more"
          aria-label={t('boards.commands', {
            defaultValue: 'Commands for {{name}}',
            name: board.name,
          })}
          onClick={(e) => {
            context(e, target);
          }}
        >
          ⋯
        </button>
      </div>
      {expanded.has(board.id) && (
        <ul className="board-map-list" aria-label={t('boards.mapsInBoard', { name: board.name })}>
          {children.map((map) => (
            <BoardListMapRow
              key={map.id}
              map={map}
              active={active}
              controller={controller}
              isGm={isGm}
              t={t}
            />
          ))}
          {children.length === 0 && <li className="nav-empty">{t('boards.noMaps')}</li>}
        </ul>
      )}
    </li>
  );
}
