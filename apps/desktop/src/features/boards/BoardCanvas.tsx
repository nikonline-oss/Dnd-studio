import { useTranslation } from 'react-i18next';
import type { BoardEdgeDto, BoardNodeDto, TriggerDto } from '@/shared/ipc/client';
import { BoardCard } from './BoardCard';
import { BoardEdges } from './BoardEdges';
import type { BoardCommands } from './boardCommands';
import type { BoardGestures } from './useBoardGestures';
import type { BoardContext, Selected, Setter } from './boardTypes';

interface CanvasProps {
  boardId: string;
  nodes: BoardNodeDto[];
  edges: BoardEdgeDto[];
  triggers: TriggerDto[];
  byId: Map<string, BoardNodeDto>;
  isGm: boolean;
  selected: Selected;
  setSelected: Setter<Selected>;
  connecting: boolean;
  editing: string | null;
  setEditing: Setter<string | null>;
  setContext: Setter<BoardContext | null>;
  commands: BoardCommands;
  gestures: BoardGestures;
}

export function BoardCanvas({
  boardId,
  nodes,
  edges,
  triggers,
  byId,
  isGm,
  selected,
  setSelected,
  connecting,
  editing,
  setEditing,
  setContext,
  commands,
  gestures,
}: CanvasProps) {
  const { t } = useTranslation();
  const {
    canvas,
    view,
    position,
    sizeOf,
    onCanvasDown,
    onMove,
    onUp,
    onWheel,
    onNodeDown,
    onResizeDown,
    resetGesture,
  } = gestures;
  return (
    <div
      ref={canvas}
      className={connecting ? 'board-canvas connecting' : 'board-canvas'}
      role="application"
      aria-label={t('boards.canvas')}
      onPointerDown={onCanvasDown}
      onPointerMove={onMove}
      onPointerUp={onUp}
      onPointerCancel={onUp}
      onWheel={onWheel}
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
        resetGesture();
        const element = e.target as Element;
        const nodeId = element.closest('[data-node-id]')?.getAttribute('data-node-id') ?? null;
        const edgeId = element.closest('[data-edge-id]')?.getAttribute('data-edge-id') ?? null;
        if (nodeId) setSelected({ kind: 'node', id: nodeId });
        else if (edgeId) setSelected({ kind: 'edge', id: edgeId });
        setContext({ x: e.clientX, y: e.clientY, nodeId, edgeId });
      }}
    >
      <div
        className="board-world"
        style={{ transform: `translate(${view.x}px, ${view.y}px) scale(${view.zoom})` }}
      >
        <BoardEdges
          boardId={boardId}
          nodes={nodes}
          edges={edges}
          triggers={triggers}
          byId={byId}
          isGm={isGm}
          selected={selected}
          setSelected={setSelected}
          position={position}
          sizeOf={sizeOf}
        />

        {nodes.map((node) => {
          const at = position(node);
          const size = sizeOf(node);
          return (
            <BoardCard
              key={node.id}
              node={node}
              x={at.x}
              y={at.y}
              width={size.w}
              height={size.h}
              onResizeDown={(e) => {
                onResizeDown(node, e);
              }}
              selected={selected?.kind === 'node' && selected.id === node.id}
              isGm={isGm}
              editing={editing === node.id}
              onPointerDown={(e) => {
                onNodeDown(node, e);
              }}
              onEdit={() => {
                if (isGm && node.content.type === 'note') setEditing(node.id);
              }}
              onSave={(markdown) => {
                setEditing(null);
                if (node.content.type !== 'note' || markdown === node.content.markdown) return;
                commands.updateNode(node, { content: { type: 'note', markdown } });
              }}
            />
          );
        })}
      </div>
      {nodes.length === 0 && (
        <p className="board-empty muted">
          {isGm ? t('boards.emptyBoard') : t('boards.nothingYet')}
        </p>
      )}
    </div>
  );
}
