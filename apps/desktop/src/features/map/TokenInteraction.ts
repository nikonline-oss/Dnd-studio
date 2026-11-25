import type { TokenLayer, TokenView } from './TokenLayer';
import type { MapMovementPreview } from './MapMovementPreview';
import type { TokenMove } from './sceneTypes';
import { CLICK_SLOP_PX, type ScenePointer } from './sceneInput';
import type { TokenPointer, TokenSurface } from './tokenInteractionTypes';
import { snapToGrid, tokenPosition } from './tokenMath';
import { shortestMovementPath } from './movementPath';
import type { Point } from './viewport';

/** Token gesture and route state. The layers retain display nodes and landing reconciliation. */
export class TokenInteraction {
  private tokenViews: TokenView[] = [];
  private tokenDrag: {
    id: string;
    dx: number;
    dy: number;
    start: Point;
    moved: boolean;
  } | null = null;
  private combatMovement = false;
  private movementTokenId: string | null = null;

  constructor(
    private readonly tokens: TokenLayer,
    private readonly movement: MapMovementPreview,
    private readonly surface: TokenSurface,
    private readonly onMoveToken: (move: TokenMove) => void,
    private readonly onSelectToken: (id: string | null) => void,
  ) {}

  get hasDrag(): boolean {
    return this.tokenDrag !== null;
  }
  get combat(): boolean {
    return this.combatMovement;
  }
  get hasPlan(): boolean {
    return this.movementTokenId !== null;
  }

  setViews(views: TokenView[]): void {
    this.tokenViews = views;
    if (this.tokenDrag && !views.some((v) => v.token.id === this.tokenDrag?.id && v.movable))
      this.endDrag();
    if (
      this.movementTokenId &&
      !views.some((v) => v.token.id === this.movementTokenId && v.movable)
    )
      this.clearPlan();
    this.refresh();
  }

  refresh(): void {
    const { grid } = this.surface.viewport();
    if (grid) this.tokens.show(this.tokenViews, grid, this.surface.grabbable());
  }

  setCombat(on: boolean): boolean {
    if (on === this.combatMovement) return false;
    this.combatMovement = on;
    this.cancel();
    return true;
  }

  endDrag(): void {
    this.tokenDrag = null;
    this.tokens.release();
    this.refresh();
  }

  grab(id: string, event: ScenePointer): void {
    const view = this.tokenViews.find((v) => v.token.id === id);
    if (!view || this.surface.hasTool()) return;
    this.clearPlan();
    this.onSelectToken(id);
    if (this.combatMovement) this.movementTokenId = id;
    const at = this.surface.toMap(event);
    this.tokenDrag = {
      id,
      dx: at.x - view.token.x / 16,
      dy: at.y - view.token.y / 16,
      start: { x: event.global.x, y: event.global.y },
      moved: false,
    };
  }

  move(event: ScenePointer): void {
    const { map } = this.surface.viewport();
    const drag = this.tokenDrag;
    if (!drag || !map) return;
    if (!drag.moved) {
      const distance = Math.hypot(event.global.x - drag.start.x, event.global.y - drag.start.y);
      if (distance < CLICK_SLOP_PX) return;
      drag.moved = true;
    }
    const p = this.dragPoint(event);
    if (this.combatMovement) {
      this.surface.setCursor('grabbing');
      this.drawPath(p);
      return;
    }
    const clamped = tokenPosition(p, map);
    this.tokens.dragTo(drag.id, clamped.x / 16, clamped.y / 16);
  }

  /** True when token release consumed the event; scene routing owns the button guard. */
  up(event: TokenPointer): boolean {
    const drag = this.tokenDrag;
    if (drag && !drag.moved) {
      this.cancel();
      this.onSelectToken(drag.id);
      return true;
    }
    const { map, grid } = this.surface.viewport();
    if (drag && map && this.combatMovement) {
      const token = this.tokenViews.find((view) => view.token.id === drag.id)?.token;
      const destination = this.pathAt(this.dragPoint(event))?.at(-1);
      this.cancel();
      if (token && destination) {
        const final = tokenPosition(destination, map);
        if (final.x !== token.x || final.y !== token.y) {
          this.onMoveToken({ id: token.id, ...final, final: true });
        }
      }
      return true;
    }
    if (drag && map) {
      const p = this.dragPoint(event);
      const snapped = event.altKey || !grid ? p : snapToGrid(p, grid);
      const final = tokenPosition(snapped, map);
      this.tokens.dragTo(drag.id, final.x / 16, final.y / 16);
      this.onMoveToken({ id: drag.id, ...final, final: true });
      this.tokenDrag = null;
      this.tokens.release(final);
      return true;
    }
    return false;
  }

  private dragPoint(event: ScenePointer): Point {
    const at = this.surface.toMap(event);
    const drag = this.tokenDrag;
    return drag ? { x: at.x - drag.dx, y: at.y - drag.dy } : at;
  }

  private pathAt(destination: Point): Point[] | null {
    const token = this.tokenViews.find((view) => view.token.id === this.movementTokenId)?.token;
    const { grid, map } = this.surface.viewport();
    if (!token || !grid || !map) return null;
    return shortestMovementPath({ x: token.x / 16, y: token.y / 16 }, destination, grid, map);
  }

  private drawPath(destination: Point): void {
    this.movement.clearPath();
    this.movement.hide();
    const path = this.pathAt(destination);
    const { grid, zoom } = this.surface.viewport();
    this.movement.draw(path, grid, zoom);
  }

  cancel(): void {
    this.endDrag();
    this.clearPlan();
  }

  clearPlan(): void {
    this.movement.hide();
    this.movementTokenId = null;
    this.movement.clearPath();
    this.surface.setCursor(this.surface.idleCursor());
  }
}
