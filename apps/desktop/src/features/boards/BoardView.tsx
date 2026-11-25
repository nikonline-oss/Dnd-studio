import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useCampaign, useSnapshotSelect, useSubmitIntent } from '@/shared/game/useGame';
import { useRemote } from '@/shared/game/useRemote';
import { ErrorText } from '@/shared/ui/ErrorText';
import { BoardToolbar } from './BoardToolbar';
import { BoardCanvas } from './BoardCanvas';
import { BoardSelection } from './BoardSelection';
import { BoardDialogs } from './BoardDialogs';
import { boardCommands } from './boardCommands';
import { useBoardCreation } from './useBoardCreation';
import { useBoardGestures } from './useBoardGestures';
import { useBoardMenus } from './useBoardMenus';
import type { Selected } from './boardTypes';

/**
 * A board in a center tab (ADR-0024): cards (notes, links, pictures) and the lines between them
 * on a pannable, zoomable canvas. GM roles arrange it and decide what players see; players see
 * what is open to them, read-only. Every change is an intent.
 */
export function BoardView({
  boardId,
  onTriggerTemplate,
}: {
  boardId: string;
  onTriggerTemplate?: (position: { x: number; y: number }) => void;
}) {
  const { t } = useTranslation();
  const submit = useSubmitIntent();
  const { data: campaign } = useCampaign();
  const isGm = campaign?.role === 'gm' || campaign?.role === 'co_gm';
  const remote = useRemote();
  const canImport =
    isGm &&
    (remote === null ||
      remote.status.state === 'online' ||
      (remote.hosted && remote.status.state === 'reconnecting'));
  const board = useSnapshotSelect((s) => s.boards.find((b) => b.id === boardId));
  const assets = useSnapshotSelect((s) => s.assets) ?? [];
  const maps = useSnapshotSelect((s) => s.maps) ?? [];
  const nodes = useSnapshotSelect((s) => s.board_nodes.filter((n) => n.board_id === boardId));
  const edges = useSnapshotSelect((s) => s.board_edges.filter((e) => e.board_id === boardId));
  const triggers = useSnapshotSelect((s) => s.triggers);

  const [selected, setSelected] = useState<Selected>(null);
  const [connecting, setConnecting] = useState(false);
  const [editing, setEditing] = useState<string | null>(null);
  const commands = boardCommands(submit, boardId);
  const gestures = useBoardGestures({
    nodes,
    isGm,
    editing,
    selected,
    connecting,
    setSelected,
    setConnecting,
    commands,
  });
  const creation = useBoardCreation({
    boardId,
    submit,
    maps,
    nodes: nodes ?? [],
    spawnPoint: gestures.spawnPoint,
    setSelected,
  });
  const menus = useBoardMenus({
    nodes: nodes ?? [],
    edges: edges ?? [],
    maps,
    assets,
    isGm,
    commands,
    setEditing,
    setSelected,
    setConnecting,
  });
  if (!board || !nodes || !edges) return <p className="muted">{t('boards.missing')}</p>;
  const byId = new Map(nodes.map((n) => [n.id, n]));
  const selectedNode = selected?.kind === 'node' ? byId.get(selected.id) : undefined;
  const selectedEdge =
    selected?.kind === 'edge' ? edges.find((e) => e.id === selected.id) : undefined;
  const { context, setContext } = menus;
  const { spawnPoint, setView } = gestures;
  return (
    <section className="board-view" aria-label={board.name}>
      {isGm && (
        <BoardToolbar
          onTemplate={
            onTriggerTemplate
              ? () => {
                  onTriggerTemplate(spawnPoint());
                }
              : undefined
          }
          contextRequest={context && !context.nodeId && !context.edgeId ? context : null}
          onCloseContext={() => {
            setContext(null);
          }}
          onImportMap={canImport ? creation.onImportMap : undefined}
          onMap={creation.onMap}
          onNote={creation.onNote}
          onLink={creation.onLink}
          onImage={creation.onImage}
          onTrigger={creation.onTrigger}
          connecting={connecting}
          canConnect={selectedNode !== undefined}
          onConnect={() => {
            setConnecting((c) => !c);
          }}
          onResetView={() => {
            setView({ x: 40, y: 40, zoom: 1 });
          }}
          disabled={submit.isPending || creation.isPending}
        />
      )}
      <BoardCanvas
        boardId={boardId}
        nodes={nodes}
        edges={edges}
        triggers={triggers ?? []}
        byId={byId}
        isGm={isGm}
        selected={selected}
        setSelected={setSelected}
        connecting={connecting}
        editing={editing}
        setEditing={setEditing}
        setContext={setContext}
        commands={commands}
        gestures={gestures}
      />
      <BoardSelection
        isGm={isGm}
        selectedNode={selectedNode}
        selectedEdge={selectedEdge}
        connecting={connecting}
        setConnecting={setConnecting}
        setSelected={setSelected}
        setEditing={setEditing}
        commands={commands}
        submit={submit}
      />
      {connecting && <p className="board-hint">{t('boards.connectHint')}</p>}
      <BoardDialogs
        menus={menus}
        byId={byId}
        edges={edges}
        submit={submit}
        commands={commands}
        setSelected={setSelected}
      />
      <ErrorText error={creation.error ?? submit.error} />
    </section>
  );
}
