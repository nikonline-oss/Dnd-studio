import { cardLine } from './geometry';
import type { BoardEdgeDto, BoardNodeDto, TriggerDto } from '@/shared/ipc/client';
import type { BoardGestures } from './useBoardGestures';
import type { Selected, Setter } from './boardTypes';

interface EdgeProps {
  boardId: string;
  nodes: BoardNodeDto[];
  edges: BoardEdgeDto[];
  triggers: TriggerDto[];
  byId: Map<string, BoardNodeDto>;
  isGm: boolean;
  selected: Selected;
  setSelected: Setter<Selected>;
  position: BoardGestures['position'];
  sizeOf: BoardGestures['sizeOf'];
}

export function BoardEdges({
  boardId,
  nodes,
  edges,
  triggers,
  byId,
  isGm,
  selected,
  setSelected,
  position,
  sizeOf,
}: EdgeProps) {
  const triggerLines = isGm ? linesOfTriggers(nodes, triggers) : [];
  return (
    <svg className="board-edges" aria-hidden={!isGm}>
      <defs>
        <marker
          id={`arrow-${boardId}`}
          viewBox="0 0 10 10"
          refX="9"
          refY="5"
          markerWidth="8"
          markerHeight="8"
          orient="auto-start-reverse"
        >
          <path d="M0 0L10 5L0 10z" className="board-arrow" />
        </marker>
      </defs>
      {edges.map((edge) => {
        const from = byId.get(edge.from);
        const to = byId.get(edge.to);
        if (!from || !to) return null;
        const { start: a, end } = cardLine(
          { at: position(from), size: sizeOf(from) },
          { at: position(to), size: sizeOf(to) },
        );
        const isSelected = selected?.kind === 'edge' && selected.id === edge.id;
        return (
          <g
            key={edge.id}
            className="board-edge"
            data-edge-id={edge.id}
            data-hidden={edge.visibility === 'gm'}
            data-selected={isSelected}
            onPointerDown={(e) => {
              e.stopPropagation();
            }}
            onClick={() => {
              if (isGm) setSelected({ kind: 'edge', id: edge.id });
            }}
          >
            <line x1={a.x} y1={a.y} x2={end.x} y2={end.y} className="board-edge-hit" />
            <line
              x1={a.x}
              y1={a.y}
              x2={end.x}
              y2={end.y}
              className="board-edge-line"
              markerEnd={edge.directed ? `url(#arrow-${boardId})` : undefined}
            />
            {edge.label && (
              <text x={(a.x + end.x) / 2} y={(a.y + end.y) / 2 - 6} className="board-edge-label">
                {edge.label}
              </text>
            )}
          </g>
        );
      })}
      {/* What triggers on this board open: drawn, not stored. */}
      {triggerLines.map(({ key, from, to }) => {
        const { start: a, end } = cardLine(
          { at: position(from), size: sizeOf(from) },
          { at: position(to), size: sizeOf(to) },
        );
        return (
          <line
            key={key}
            x1={a.x}
            y1={a.y}
            x2={end.x}
            y2={end.y}
            className="board-trigger-line"
            markerEnd={`url(#arrow-${boardId})`}
          />
        );
      })}
    </svg>
  );
}

/** Lines from each trigger block to the cards of this board its steps open or hide. */
function linesOfTriggers(
  nodes: BoardNodeDto[],
  triggers: TriggerDto[],
): { key: string; from: BoardNodeDto; to: BoardNodeDto }[] {
  const byId = new Map(nodes.map((n) => [n.id, n]));
  return nodes.flatMap((block) => {
    if (block.content.type !== 'trigger') return [];
    const triggerId = block.content.id;
    const trigger = triggers.find((tr) => tr.id === triggerId);
    if (!trigger) return [];
    return trigger.definition.steps.flatMap(({ action }, i) => {
      const target =
        action.type === 'reveal' && action.target.kind === 'node'
          ? action.target.id
          : action.type === 'set_node_visibility'
            ? action.node
            : null;
      const to = target === null ? undefined : byId.get(target);
      return to ? [{ key: `${block.id}:${i}`, from: block, to }] : [];
    });
  });
}
