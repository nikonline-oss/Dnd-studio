import type { FogOpKind, ZoneDto, ZoneLabel, ZoneShape } from '@/shared/ipc/client';

/** A token position to send; `final` on drop (snapped to the grid). */
export interface TokenMove {
  id: string;
  x: number;
  y: number;
  final: boolean;
}

/** The GM's active tool (fog, or drawing a zone); `null` = the left button pans. */
export interface FogTool {
  shape: 'rect' | 'brush' | 'zone';
  kind: FogOpKind;
  /** Brush radius in map units. */
  radius: number;
}

/** What the GM changed about a zone in edit mode: sent as one `update_zone`. */
export interface ZoneEdit {
  shape?: ZoneShape;
  label?: ZoneLabel;
}

/** Zone edit mode callbacks (GM roles, ADR-0024). */
export interface ZoneEditCallbacks {
  /** A zone was clicked (`null`: the empty map). */
  onSelect: (zoneId: string | null) => void;
  /** A zone, one of its handles or its name was dragged and dropped. */
  onEdit: (zone: ZoneDto, edit: ZoneEdit) => void;
  /** The zone's name was double-clicked. */
  onRename: (zoneId: string) => void;
}
