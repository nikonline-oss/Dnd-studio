import { useTranslation } from 'react-i18next';
import type { BoardEdgeDto, BoardNodeDto } from '@/shared/ipc/client';
import { ConfirmDelete, IconButton } from '@/shared/ui/IconButton';
import { InlineEdit } from '@/shared/ui/InlineEdit';
import type { BoardCommands, BoardSubmit } from './boardCommands';
import type { Selected, Setter } from './boardTypes';

interface SelectionProps {
  isGm: boolean;
  selectedNode: BoardNodeDto | undefined;
  selectedEdge: BoardEdgeDto | undefined;
  connecting: boolean;
  setConnecting: Setter<boolean>;
  setSelected: Setter<Selected>;
  setEditing: Setter<string | null>;
  commands: BoardCommands;
  submit: BoardSubmit;
}

export function BoardSelection({
  isGm,
  selectedNode,
  selectedEdge,
  connecting,
  setConnecting,
  setSelected,
  setEditing,
  commands,
  submit,
}: SelectionProps) {
  const { t } = useTranslation();
  const { setNodeVisibility, updateEdge } = commands;
  return (
    <>
      {' '}
      {isGm && selectedNode && (
        <div className="board-selection" role="toolbar" aria-label={t('boards.card')}>
          <IconButton
            icon={selectedNode.visibility === 'players' ? 'eye' : 'eyeOff'}
            label={
              selectedNode.visibility === 'players'
                ? t('boards.shownToPlayers')
                : t('boards.gmOnly')
            }
            aria-pressed={selectedNode.visibility === 'players'}
            onClick={() => {
              setNodeVisibility(
                selectedNode,
                selectedNode.visibility === 'players' ? 'gm' : 'players',
              );
            }}
          >
            {selectedNode.visibility === 'players'
              ? t('boards.shownToPlayers')
              : t('boards.gmOnly')}
          </IconButton>
          {selectedNode.content.type === 'note' && (
            <IconButton
              icon="note"
              label={t('boards.editNote')}
              onClick={() => {
                setEditing(selectedNode.id);
              }}
            />
          )}
          <IconButton
            icon="link"
            label={t('boards.connect')}
            aria-pressed={connecting}
            onClick={() => {
              setConnecting((c) => !c);
            }}
          />
          <ConfirmDelete
            label={
              selectedNode.content.type === 'link' && selectedNode.content.target.kind === 'map'
                ? t('boards.deleteMapEverywhere', {
                    defaultValue:
                      'Delete map everywhere, including its tokens and other board links',
                  })
                : t('boards.deleteCard')
            }
            onConfirm={() => {
              setSelected(null);
              submit.mutate({
                intent: { kind: 'delete_board_node', id: selectedNode.id },
                expectedVersion: selectedNode.version,
              });
            }}
          />
        </div>
      )}
      {isGm && selectedEdge && (
        <div className="board-selection" role="toolbar" aria-label={t('boards.line')}>
          <InlineEdit
            value={selectedEdge.label || t('boards.noLabel')}
            label={t('boards.lineLabel')}
            onCommit={(label) => {
              updateEdge(selectedEdge, { label });
            }}
          />
          <label className="inline">
            <input
              type="checkbox"
              checked={selectedEdge.directed}
              onChange={(e) => {
                updateEdge(selectedEdge, { directed: e.target.checked });
              }}
            />
            {t('boards.arrow')}
          </label>
          <IconButton
            icon={selectedEdge.visibility === 'players' ? 'eye' : 'eyeOff'}
            label={
              selectedEdge.visibility === 'players'
                ? t('boards.shownToPlayers')
                : t('boards.gmOnly')
            }
            aria-pressed={selectedEdge.visibility === 'players'}
            onClick={() => {
              updateEdge(selectedEdge, {
                visibility: selectedEdge.visibility === 'players' ? 'gm' : 'players',
              });
            }}
          />
          <ConfirmDelete
            label={t('boards.deleteLine')}
            onConfirm={() => {
              setSelected(null);
              submit.mutate({
                intent: { kind: 'delete_board_edge', id: selectedEdge.id },
                expectedVersion: selectedEdge.version,
              });
            }}
          />
        </div>
      )}
    </>
  );
}
