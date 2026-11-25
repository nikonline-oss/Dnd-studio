import type { Dispatch, SetStateAction } from 'react';
import type { BoardEdgeDto } from '@/shared/ipc/client';

export type Point = { x: number; y: number };

export type Size = { w: number; h: number };

export type Selected = { kind: 'node'; id: string } | { kind: 'edge'; id: string } | null;
export type View = Point & { zoom: number };

export type Setter<T> = Dispatch<SetStateAction<T>>;
export type BoardContext = Point & { nodeId: string | null; edgeId: string | null };

export type EdgeRename = { edge: BoardEdgeDto; label: string };

export type MapRename = { id: string; name: string; version: number };
/** Board coordinates are Units16 (ADR-0016); CSS pixels at zoom 1 are multiplied by U. */
export const U = 16;
