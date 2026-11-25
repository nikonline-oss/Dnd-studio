import type { ZoneDto } from '@/shared/ipc/client';
import type { Point16 } from './zoneEdit';
import type { ZoneEdit, ZoneEditCallbacks } from './sceneTypes';
import type { ZoneDrag, ZoneOverride, ZoneEditSurface } from './zoneInteractionTypes';
import { grabZone, zoneFromDrag } from './zoneInteractionGeometry';

import { CLICK_SLOP_PX, type ScenePointer } from './sceneInput';
const DOUBLE_CLICK_MS = 400;

/** One owner for zone data, the current grab, optimistic preview and double-press history. */
export class ZoneInteraction {
  private zoneList: ZoneDto[] = [];
  private selectedZone: string | null = null;
  /** The zone being dragged in edit mode and from where (Units16). */
  private zoneDrag: ZoneDrag | null = null;
  /** Shown instead of the zone while dragging, and until the change comes back. */
  private zoneOverride: ZoneOverride | null = null;
  private lastLabelPress: { zoneId: string; time: number } | null = null;
  constructor(
    private readonly surface: ZoneEditSurface,
    private readonly callbacks: ZoneEditCallbacks,
  ) {}

  get selectedId(): string | null {
    return this.selectedZone;
  }

  get hasDrag(): boolean {
    return this.zoneDrag !== null;
  }

  displayZones(): ZoneDto[] {
    const override = this.zoneOverride?.zone;
    return override
      ? this.zoneList.map((z) => (z.id === override.id ? override : z))
      : this.zoneList;
  }

  setZones(zones: ZoneDto[], selected: string | null): void {
    this.zoneList = zones;
    this.selectedZone = selected;
    // A sent change is shown until the zone comes back changed (or the request fails).
    const shown = this.zoneOverride;
    if (shown?.sent) {
      const current = zones.find((z) => z.id === shown.zone.id);
      if (!current || current.version !== shown.zone.version) this.zoneOverride = null;
    }
  }

  /** Drops a change still shown after its request failed. */
  clearOverride(): void {
    if (this.zoneOverride?.sent) {
      this.zoneOverride = null;
      this.surface.changed();
    }
  }

  /** Cancel a grab and unsent preview. Caller batches redraw; sent edits still await ack/rejection. */
  cancel(): boolean {
    this.zoneDrag = null;
    this.lastLabelPress = null;
    if (this.zoneOverride && !this.zoneOverride.sent) {
      this.zoneOverride = null;
      return true;
    }
    return false;
  }

  private zoneGrabAt(at: Point16) {
    return grabZone(
      this.zoneList,
      this.selectedZone,
      at,
      this.surface.viewport().zoom,
      this.surface.labelBox,
    );
  }

  private draggedZone(drag: ZoneDrag, event: ScenePointer): ZoneDto | null {
    const map = this.surface.viewport().map;
    if (!map) return null;
    const at = this.surface.toMap16(event);
    return zoneFromDrag(drag, at, map);
  }

  /** A press in edit mode: select, start a drag, or rename on a double click on the name. */
  down(event: ScenePointer): boolean {
    const at = this.surface.toMap16(event);
    const hit = this.zoneGrabAt(at);
    if (!hit) {
      this.lastLabelPress = null;
      if (this.selectedZone !== null) this.callbacks.onSelect(null);
      return false;
    }
    if (hit.zone.id !== this.selectedZone) this.callbacks.onSelect(hit.zone.id);
    if (hit.grab.kind === 'label') {
      const last = this.lastLabelPress;
      const now = performance.now();
      if (last?.zoneId === hit.zone.id && now - last.time < DOUBLE_CLICK_MS) {
        this.lastLabelPress = null;
        this.callbacks.onRename(hit.zone.id);
        return true;
      }
      this.lastLabelPress = { zoneId: hit.zone.id, time: now };
    }
    this.zoneDrag = {
      zone: hit.zone,
      grab: hit.grab,
      from: at,
      start: { x: event.global.x, y: event.global.y },
      moved: false,
    };
    return true;
  }

  move(event: ScenePointer): void {
    const drag = this.zoneDrag;
    if (drag) {
      if (!drag.moved) {
        const distance = Math.hypot(event.global.x - drag.start.x, event.global.y - drag.start.y);
        if (distance < CLICK_SLOP_PX) return;
        drag.moved = true;
        this.lastLabelPress = null;
      }
      const zone = this.draggedZone(drag, event);
      if (zone) {
        this.zoneOverride = { zone, sent: false };
        this.surface.changed();
      }
      return;
    }
    const hit = this.zoneGrabAt(this.surface.toMap16(event));
    this.surface.setCursor(!hit ? 'default' : hit.grab.kind === 'handle' ? 'crosshair' : 'move');
  }

  up(event: ScenePointer): void {
    const drag = this.zoneDrag;
    this.zoneDrag = null;
    if (!drag?.moved) return;
    const zone = this.draggedZone(drag, event);
    if (!zone) {
      this.zoneOverride = null;
      this.surface.changed();
      return;
    }
    const edit: ZoneEdit = {};
    if (JSON.stringify(zone.shape) !== JSON.stringify(drag.zone.shape)) edit.shape = zone.shape;
    if (zone.label && JSON.stringify(zone.label) !== JSON.stringify(drag.zone.label)) {
      edit.label = zone.label;
    }
    if (!edit.shape && !edit.label) {
      this.zoneOverride = null;
      this.surface.changed();
      return;
    }
    this.zoneOverride = { zone, sent: true };
    this.surface.changed();
    this.callbacks.onEdit(drag.zone, edit);
  }
}
