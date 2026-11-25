import { useEffect, useRef, useState, type PointerEvent, type WheelEvent } from 'react';
import type { BoardNodeDto } from '@/shared/ipc/client';
import type { BoardCommands } from './boardCommands';
import { U, type Point, type Selected, type Setter, type Size, type View } from './boardTypes';

/** A press that moves less than this (CSS px) is a click, not a drag. */
const DRAG_THRESHOLD = 4;
/** How long a dropped card keeps its local position while the move comes back (ms). */
const LANDING_MS = 3000;
const MIN_ZOOM = 0.2;
/** Smallest card a GM can resize to (CSS px; the core allows 16). */
const MIN_CARD = 48;
const MAX_ZOOM = 2.5;

interface GestureOptions {
  nodes: BoardNodeDto[] | undefined;
  isGm: boolean;
  editing: string | null;
  selected: Selected;
  connecting: boolean;
  setSelected: Setter<Selected>;
  setConnecting: Setter<boolean>;
  commands: BoardCommands;
}

export function useBoardGestures({
  nodes,
  isGm,
  editing,
  selected,
  connecting,
  setSelected,
  setConnecting,
  commands,
}: GestureOptions) {
  const [view, setView] = useState<View>({ x: 40, y: 40, zoom: 1 });
  /** Cards dragged or just dropped here: shown at the local position (px). */
  const [local, setLocal] = useState<Record<string, Point>>({});
  /** Cards being resized or just resized here: shown at the local size (px). */
  const [sizes, setSizes] = useState<Record<string, Size>>({});
  const canvas = useRef<HTMLDivElement>(null);
  const gesture = useRef<
    | { kind: 'pan'; from: Point; moved: boolean }
    | {
        kind: 'node';
        id: string;
        from: Point;
        start: Point;
        moved: boolean;
      }
    | {
        kind: 'resize';
        id: string;
        from: Point;
        start: Size;
        moved: boolean;
      }
    | null
  >(null);

  // A dropped card returns to the events' position once they bring the drop point.
  useEffect(() => {
    if (!nodes) return;
    if (gesture.current) return;
    setLocal((current) => {
      const landed = nodes.filter((node) => {
        const at = current[node.id];
        return at && node.x === Math.round(at.x * U) && node.y === Math.round(at.y * U);
      });
      return landed.reduce((acc, node) => without(acc, node.id), current);
    });
  }, [nodes]);

  const position = (node: BoardNodeDto) => local[node.id] ?? { x: node.x / U, y: node.y / U };
  const sizeOf = (node: BoardNodeDto) =>
    sizes[node.id] ?? { w: node.width / U, h: node.height / U };
  /** Canvas point (CSS px, relative to the canvas) → board px. */
  const toBoard = (cx: number, cy: number) => ({
    x: (cx - view.x) / view.zoom,
    y: (cy - view.y) / view.zoom,
  });
  /** Where a new card goes: the middle of what is on screen. */
  const spawnPoint = () => {
    const rect = canvas.current?.getBoundingClientRect();
    const p = toBoard((rect?.width ?? 600) / 2, (rect?.height ?? 400) / 2);
    return { x: Math.round(p.x * U), y: Math.round(p.y * U) };
  };
  const onCanvasDown = (e: PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0 && e.button !== 1) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    gesture.current = { kind: 'pan', from: { x: e.clientX, y: e.clientY }, moved: false };
  };
  const onNodeDown = (node: BoardNodeDto, e: PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.stopPropagation();
    if (editing === node.id) return;
    canvas.current?.setPointerCapture(e.pointerId);
    gesture.current = {
      kind: 'node',
      id: node.id,
      from: { x: e.clientX, y: e.clientY },
      start: position(node),
      moved: false,
    };
  };
  const onResizeDown = (node: BoardNodeDto, e: PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.stopPropagation();
    canvas.current?.setPointerCapture(e.pointerId);
    gesture.current = {
      kind: 'resize',
      id: node.id,
      from: { x: e.clientX, y: e.clientY },
      start: sizeOf(node),
      moved: false,
    };
  };
  const onMove = (e: PointerEvent<HTMLDivElement>) => {
    const g = gesture.current;
    if (!g) return;
    const dx = e.clientX - g.from.x;
    const dy = e.clientY - g.from.y;
    if (!g.moved && Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
    g.moved = true;
    if (g.kind === 'pan') {
      g.from = { x: e.clientX, y: e.clientY };
      setView((v) => ({ ...v, x: v.x + dx, y: v.y + dy }));
    } else if (g.kind === 'resize') {
      setSizes((s) => ({
        ...s,
        [g.id]: {
          w: Math.max(MIN_CARD, g.start.w + dx / view.zoom),
          h: Math.max(MIN_CARD, g.start.h + dy / view.zoom),
        },
      }));
    } else if (isGm) {
      setLocal((l) => ({
        ...l,
        [g.id]: { x: g.start.x + dx / view.zoom, y: g.start.y + dy / view.zoom },
      }));
    }
  };
  const onUp = () => {
    const g = gesture.current;
    gesture.current = null;
    if (!g) return;
    if (g.kind === 'pan') {
      if (!g.moved) {
        setSelected(null);
        setConnecting(false);
      }
      return;
    }
    if (g.kind === 'resize') {
      const size = sizes[g.id];
      const node = nodes?.find((n) => n.id === g.id);
      if (!g.moved || !size || !node) return;
      commands.updateNode(node, { width: Math.round(size.w * U), height: Math.round(size.h * U) });
      window.setTimeout(() => {
        setSizes((s) => without(s, g.id));
      }, LANDING_MS);
      return;
    }
    if (!g.moved || !isGm) {
      // A click: select, or finish a connection.
      if (connecting && selected?.kind === 'node' && selected.id !== g.id) {
        commands.connect(selected.id, g.id);
        setConnecting(false);
      }
      setSelected({ kind: 'node', id: g.id });
      return;
    }
    const at = local[g.id];
    if (!at) return;
    commands.moveNode(g.id, at);
    window.setTimeout(() => {
      setLocal((l) => without(l, g.id));
    }, LANDING_MS);
  };
  const onWheel = (e: WheelEvent<HTMLDivElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const cx = e.clientX - rect.left;
    const cy = e.clientY - rect.top;
    setView((v) => {
      const zoom = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, v.zoom * Math.exp(-e.deltaY * 0.0015)));
      // Zoom at the cursor: the board point under it stays under it.
      const bx = (cx - v.x) / v.zoom;
      const by = (cy - v.y) / v.zoom;
      return { zoom, x: cx - bx * zoom, y: cy - by * zoom };
    });
  };
  const resetGesture = () => {
    gesture.current = null;
  };
  return {
    canvas,
    view,
    setView,
    position,
    sizeOf,
    spawnPoint,
    onCanvasDown,
    onNodeDown,
    onResizeDown,
    onMove,
    onUp,
    onWheel,
    resetGesture,
  };
}

/** `record` without `key` (the same object when it has none). */
function without<T>(record: Record<string, T>, key: string): Record<string, T> {
  if (!(key in record)) return record;
  return Object.fromEntries(Object.entries(record).filter(([k]) => k !== key));
}

export type BoardGestures = ReturnType<typeof useBoardGestures>;
