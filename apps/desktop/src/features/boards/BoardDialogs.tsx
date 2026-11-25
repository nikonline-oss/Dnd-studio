import { useTranslation } from 'react-i18next';
import type { BoardEdgeDto, BoardNodeDto } from '@/shared/ipc/client';
import { ContextMenu } from '@/shared/ui/ContextMenu';
import type { BoardMenus } from './useBoardMenus';
import type { BoardCommands, BoardSubmit } from './boardCommands';
import type { Selected, Setter } from './boardTypes';

interface DialogProps {
  menus: BoardMenus;
  byId: Map<string, BoardNodeDto>;
  edges: BoardEdgeDto[];
  submit: BoardSubmit;
  commands: BoardCommands;
  setSelected: Setter<Selected>;
}

export function BoardDialogs({ menus, byId, edges, submit, commands, setSelected }: DialogProps) {
  const { t } = useTranslation();
  const {
    context,
    contextNode,
    contextEdge,
    menuItems,
    setContext,
    edgeRename,
    setEdgeRename,
    mapRename,
    setMapRename,
    remove,
    setRemove,
  } = menus;
  const { updateEdge } = commands;
  const removeContent = remove?.kind === 'node' ? byId.get(remove.id)?.content : undefined;
  return (
    <>
      {context && (contextNode || contextEdge) && menuItems.length > 0 && (
        <ContextMenu
          x={context.x}
          y={context.y}
          items={menuItems}
          label={t('boards.title')}
          onClose={() => {
            setContext(null);
          }}
        />
      )}
      {edgeRename && (
        <form
          className="board-selection"
          onSubmit={(e) => {
            e.preventDefault();
            updateEdge(edgeRename.edge, { label: edgeRename.label });
            setEdgeRename(null);
          }}
        >
          <input
            autoFocus
            aria-label={t('boards.lineLabel')}
            value={edgeRename.label}
            onChange={(e) => {
              setEdgeRename({ ...edgeRename, label: e.target.value });
            }}
          />
          <button type="submit">{t('boards.lineLabel')}</button>
          <button
            type="button"
            onClick={() => {
              setEdgeRename(null);
            }}
          >
            {t('boards.cancel', { defaultValue: 'Cancel' })}
          </button>
        </form>
      )}
      {mapRename && (
        <form
          className="board-selection"
          onSubmit={(e) => {
            e.preventDefault();
            const name = mapRename.name.trim();
            if (!name) return;
            submit.mutate({
              intent: {
                kind: 'update_map',
                id: mapRename.id,
                name,
                description: null,
                grid: null,
                visible_to_players: null,
              },
              expectedVersion: mapRename.version,
            });
            setMapRename(null);
          }}
        >
          <input
            autoFocus
            aria-label={t('maps.rename')}
            value={mapRename.name}
            onChange={(e) => {
              setMapRename({ ...mapRename, name: e.target.value });
            }}
          />
          <button type="submit">{t('maps.rename')}</button>
          <button
            type="button"
            onClick={() => {
              setMapRename(null);
            }}
          >
            {t('boards.cancel', { defaultValue: 'Cancel' })}
          </button>
        </form>
      )}
      {remove && (
        <div className="board-selection" role="alertdialog" aria-label={t('boards.deleteCard')}>
          <p>
            {removeContent?.type === 'link' && removeContent.target.kind === 'map'
              ? t('boards.deleteMapEverywhere', {
                  defaultValue: 'Delete map everywhere, including its tokens and other board links',
                })
              : t('common.confirmDelete')}
          </p>
          <button
            type="button"
            onClick={() => {
              setRemove(null);
            }}
          >
            {t('boards.cancel', { defaultValue: 'Cancel' })}
          </button>
          <button
            type="button"
            disabled={submit.isPending}
            onClick={() => {
              const item =
                remove.kind === 'node'
                  ? byId.get(remove.id)
                  : edges.find((edge) => edge.id === remove.id);
              if (item)
                submit.mutate({
                  intent:
                    remove.kind === 'node'
                      ? { kind: 'delete_board_node', id: item.id }
                      : { kind: 'delete_board_edge', id: item.id },
                  expectedVersion: item.version,
                });
              setRemove(null);
              setSelected(null);
            }}
          >
            {t('common.confirmDelete')}
          </button>
        </div>
      )}
    </>
  );
}
