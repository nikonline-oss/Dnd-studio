import { useTranslation } from 'react-i18next';
import { useCampaign, useSnapshotSelect, useSubmitIntent } from '@/shared/game/useGame';
import { useSelection } from '@/shared/state/selection';
import { ErrorText } from '@/shared/ui/ErrorText';
import { IconButton } from '@/shared/ui/IconButton';
import { ContextMenu } from '@/shared/ui/ContextMenu';
import { NavSection } from '@/shared/ui/NavSection';
import { useBoardListController } from './useBoardListController';
import { boardListMenu } from './boardListMenu';
import { boardListGroups } from './boardListGroups';
import { BoardListGroup } from './BoardListGroup';
import { BoardListDelete } from './BoardListDelete';
import './BoardList.css';

export function BoardList() {
  const { t } = useTranslation();
  const submit = useSubmitIntent();
  const boards = useSnapshotSelect((s) => s.boards) ?? [];
  const maps = useSnapshotSelect((s) => s.maps) ?? [];
  const nodes = useSnapshotSelect((s) => s.board_nodes) ?? [];
  const active = useSelection((s) => s.active);
  const openBoard = useSelection((s) => s.openBoard);
  const openMap = useSelection((s) => s.openMap);
  const { data: campaign } = useCampaign();
  const isGm = campaign?.role === 'gm' || campaign?.role === 'co_gm';
  const controller = useBoardListController({ boards, submit, t, openBoard, openMap });
  const { menu, deleting, context, add, setMenu } = controller;
  const groups = boardListGroups(boards, maps, nodes);
  const items = boardListMenu({ controller, isGm, submit, t });

  return (
    <div
      className="boards-navigator"
      onContextMenu={(e) => {
        context(e, null);
      }}
    >
      <NavSection
        icon="board"
        title={t('boards.title')}
        count={boards.length}
        actions={
          isGm && (
            <IconButton
              icon="plus"
              label={t('boards.add')}
              disabled={submit.isPending}
              onClick={add}
            />
          )
        }
      >
        {boards.length === 0 && (
          <p className="nav-empty">{t(isGm ? 'boards.empty' : 'boards.emptyPlayer')}</p>
        )}
        <ul className="nav-list board-nav-list" aria-label={t('boards.title')}>
          {groups.map(({ board, maps }) => (
            <BoardListGroup
              key={board.id}
              board={board}
              maps={maps}
              active={active}
              controller={controller}
              isGm={isGm}
              t={t}
            />
          ))}
        </ul>
        <ErrorText error={submit.error} />
      </NavSection>
      {menu && items.length > 0 && (
        <ContextMenu
          x={menu.x}
          y={menu.y}
          label={t('boards.title')}
          items={items}
          onClose={() => {
            setMenu(null);
          }}
        />
      )}
      {deleting && (
        <BoardListDelete deleting={deleting} controller={controller} submit={submit} t={t} />
      )}
    </div>
  );
}
