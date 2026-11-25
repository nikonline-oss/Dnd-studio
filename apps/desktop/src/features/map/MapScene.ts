// Imperative Pixi scene of one map (ADR-0017): tiled background, grid, fog (ADR-0019), camera,
// the GM's fog tools and zone edit mode (ADR-0024). React only feeds it through `show` and `setTool`; nothing here is rendered
// by React.
import { Container, type Application, type FederatedPointerEvent } from 'pixi.js';
import { FogLayer } from './FogLayer';
import { FogInteraction } from './FogInteraction';
import { TokenLayer, type TokenView } from './TokenLayer';
import { TokenInteraction } from './TokenInteraction';
import type { Size16 } from './zoneEdit';
import { ZoneInteraction } from './ZoneInteraction';
import type { ScenePointer } from './sceneInput';
import { MapCamera } from './MapCamera';
import { ZoneLayer } from './ZoneLayer';
import type { Camera, Point, Size } from './viewport';
import type {
  ActionPresentation,
  AssetDto,
  FogDto,
  FogOpKind,
  FogShape,
  Grid,
  MapDto,
  ZoneDto,
  ZoneShape,
} from '@/shared/ipc/client';
import { MapBackground } from './MapBackground';
import { MapGrid } from './MapGrid';
import { MapPluginOverlays } from './MapPluginOverlays';
import { MapToolPreview } from './MapToolPreview';
import { MapMovementPreview } from './MapMovementPreview';
import type { TokenMove, FogTool, ZoneEditCallbacks } from './sceneTypes';
export type { TokenMove, FogTool, ZoneEdit, ZoneEditCallbacks } from './sceneTypes';

export class MapScene {
  private readonly world = new Container();
  private readonly background: MapBackground;
  private readonly gridLayer: MapGrid;
  private readonly pluginOverlays = new MapPluginOverlays();
  private readonly toolPreview = new MapToolPreview();
  private readonly movement = new MapMovementPreview();
  private readonly fog: FogLayer;
  /** Zones, shown to GM roles only (ADR-0024). */
  private readonly zones = new ZoneLayer();
  private readonly zoneInteraction: ZoneInteraction;
  private readonly camera: MapCamera;
  private mapSize: Size | null = null;
  private mapId: string | null = null;
  private backgroundKey: string | null = null;
  private gridKey: string | null = null;
  private readonly fogInteraction: FogInteraction;
  private readonly tokens: TokenLayer;
  private readonly tokenInteraction: TokenInteraction;
  private grid: Grid | null = null;
  private triggeredZones: string[] = [];
  private zoneEditing = false;
  /** Input adapters share the same screen → map conversion; Units16 stays explicit. */
  private readonly toMap = (event: ScenePointer): Point => this.world.toLocal(event.global);

  private readonly setCursor = (cursor: string): void => {
    this.app.canvas.style.cursor = cursor;
  };

  constructor(
    private readonly app: Application,
    onLoadError: (error: unknown) => void,
    /** A finished fog drawing: one shape per operation to send, in order. */
    onFog: (kind: FogOpKind, shapes: FogShape[]) => void = () => undefined,
    /** A token was dropped: movement is committed only on release. */
    onMoveToken: (move: TokenMove) => void = () => undefined,
    /** A token was clicked (`null`: the empty map was clicked). */
    private readonly onSelectToken: (id: string | null) => void = () => undefined,
    /** A zone was drawn (GM roles, ADR-0024). */
    onZone: (shape: ZoneShape) => void = () => undefined,
    zoneEdit: ZoneEditCallbacks = {
      onSelect: () => undefined,
      onEdit: () => undefined,
      onRename: () => undefined,
    },
  ) {
    this.camera = new MapCamera({
      viewport: () => ({ map: this.mapSize, screen: this.screenSize() }),
      apply: (camera) => {
        this.applyCamera(camera);
      },
      setCursor: this.setCursor,
      idleCursor: () => this.idleCursor(),
      selectEmpty: () => {
        this.onSelectToken(null);
      },
    });
    this.background = new MapBackground(onLoadError);
    this.gridLayer = new MapGrid(app);
    this.fog = new FogLayer(app);
    this.fogInteraction = new FogInteraction(
      this.toolPreview,
      {
        viewport: () => ({ map: this.mapSize, zoom: this.camera.zoom }),
        toMap: this.toMap,
      },
      onFog,
      onZone,
    );
    this.tokens = new TokenLayer((id, event) => {
      this.tokenInteraction.grab(id, event);
    });
    this.tokenInteraction = new TokenInteraction(
      this.tokens,
      this.movement,
      {
        viewport: () => ({ map: this.mapSize, grid: this.grid, zoom: this.camera.zoom }),
        toMap: this.toMap,
        hasTool: () => this.fogInteraction.active,
        grabbable: () => !this.fogInteraction.active && !this.zoneEditing,
        setCursor: this.setCursor,
        idleCursor: () => this.idleCursor(),
      },
      onMoveToken,
      onSelectToken,
    );
    this.zoneInteraction = new ZoneInteraction(
      {
        viewport: () => ({ map: this.map16(), zoom: this.camera.zoom }),
        toMap16: (event) => {
          const at = this.toMap(event);
          return { x: at.x * 16, y: at.y * 16 };
        },
        labelBox: (id) => this.zones.labelBox(id),
        setCursor: this.setCursor,
        changed: () => {
          this.drawZones();
        },
      },
      zoneEdit,
    );
    // Tokens sit under the fog: players do not see what is hidden.
    this.world.addChild(
      this.background.view,
      this.gridLayer.view,
      this.tokens.view,
      this.fog.view,
      this.zones.view,
      this.toolPreview.view,
      this.movement.path,
      this.movement.label,
      this.pluginOverlays.area,
      this.pluginOverlays.range,
      this.pluginOverlays.effects,
    );
    app.stage.addChild(this.world);
    const stage = app.stage;
    stage.eventMode = 'static';
    stage.hitArea = app.screen;
    stage.on('pointerdown', this.onDown).on('globalpointermove', this.onMove);
    stage.on('pointerup', this.onUp).on('pointerupoutside', this.onCancel);
    stage.on('pointercancel', this.onCancel);
    window.addEventListener('blur', this.onCancel);
    app.canvas.addEventListener('wheel', this.onWheel, { passive: false });
    this.setCursor('grab');
    app.renderer.on('resize', this.onResize);
  }

  /**
   * Shows `map` (or nothing) with its fog: translucent for GM roles, opaque for players. Only
   * what changed is rebuilt.
   */
  show(map: MapDto | null, background: AssetDto | null, fog: FogDto | null, gmView: boolean): void {
    this.world.visible = map !== null;
    if (!map) {
      this.mapId = null;
      this.fogInteraction.cancel();
      if (this.zoneInteraction.cancel()) this.drawZones();
      return;
    }
    const sizeChanged =
      this.mapSize === null ||
      this.mapSize.width !== map.width ||
      this.mapSize.height !== map.height;
    this.mapSize = { width: map.width, height: map.height };

    const backgroundKey = `${background?.id ?? 'none'}:${map.width}x${map.height}`;
    if (backgroundKey !== this.backgroundKey) {
      this.backgroundKey = backgroundKey;
      this.background.set(map, background);
    }
    const gridKey = `${JSON.stringify(map.grid)}:${map.width}x${map.height}`;
    if (gridKey !== this.gridKey) {
      this.gridKey = gridKey;
      this.gridLayer.set(map);
    }
    this.fog.show(fog, map.width, map.height, gmView);
    if (map.id !== this.mapId || sizeChanged) {
      this.mapId = map.id;
      this.fogInteraction.cancel();
      this.tokenInteraction.endDrag();
      this.tokenInteraction.clearPlan();
      if (this.zoneInteraction.cancel()) this.drawZones();
      this.fit();
    }
    this.grid = map.grid;
    this.tokenInteraction.refresh();
  }

  /** The tokens of the shown map, bottom first. A dragged token keeps its local position. */
  setTokens(views: TokenView[]): void {
    this.tokenInteraction.setViews(views);
  }

  setZones(zones: ZoneDto[], selected: string | null = null, triggered: string[] = []): void {
    this.zoneInteraction.setZones(zones, selected);
    this.triggeredZones = triggered;
    this.drawZones();
  }

  clearZoneOverride(): void {
    this.zoneInteraction.clearOverride();
  }

  /** Zone edit mode (GM roles): the left button selects, moves and reshapes zones. */
  setZoneEditing(on: boolean): void {
    if (on === this.zoneEditing) return;
    this.zoneEditing = on;
    this.zoneInteraction.cancel();
    this.setCursor(this.idleCursor());
    this.tokenInteraction.refresh();
    this.drawZones();
  }

  /** Combat previews a route while the left button is held, then commits it on release. */
  setCombatMovement(on: boolean): void {
    if (this.tokenInteraction.setCombat(on)) this.drawZones();
  }

  /** Where a zone's name is on the canvas (CSS pixels), to rename it in place. */
  zoneLabelOnCanvas(zoneId: string): Point | null {
    const box = this.zones.labelBox(zoneId);
    return box ? this.world.toGlobal({ x: box.x / 16, y: box.y / 16 }) : null;
  }

  /** Converts a point of the canvas (CSS pixels) to map units. */
  canvasToMap(x: number, y: number): Point {
    return this.world.toLocal({ x, y });
  }

  /** Selects a fog tool (`null`: the left button pans again). */
  setTool(tool: FogTool | null): void {
    this.fogInteraction.setTool(tool);
    this.tokenInteraction.endDrag();
    if (tool) this.tokenInteraction.clearPlan();
    this.setCursor(this.idleCursor());
    // Tokens can be grabbed only without a fog tool (and outside zone edit mode).
    this.tokenInteraction.refresh();
  }

  /** The whole map in the window. */
  fit(): void {
    this.camera.fit();
  }

  showPluginRange(x: number, y: number, radius: number, square: boolean): void {
    this.pluginOverlays.showRange(x, y, radius, square);
  }

  showPluginArea(x: number, y: number, radius: number, color: string): void {
    this.pluginOverlays.showArea(x, y, radius, color);
  }

  showPluginEffects(effects: ActionPresentation[], cell: number, opacity: number): void {
    this.pluginOverlays.showEffects(effects, cell, opacity);
  }

  destroy(): void {
    this.background.invalidate();
    const stage = this.app.stage;
    stage.off('pointerdown', this.onDown).off('globalpointermove', this.onMove);
    stage.off('pointerup', this.onUp).off('pointerupoutside', this.onCancel);
    stage.off('pointercancel', this.onCancel);
    window.removeEventListener('blur', this.onCancel);
    this.app.canvas.removeEventListener('wheel', this.onWheel);
    this.app.renderer.off('resize', this.onResize);
    this.app.stage.removeChild(this.world);
    this.tokens.destroy();
    this.fog.destroy();
    this.zones.destroy();
    this.world.destroy({ children: true });
    this.background.releaseResources();
    this.gridLayer.releaseResources();
  }

  private screenSize(): Size {
    return { width: this.app.screen.width, height: this.app.screen.height };
  }

  private applyCamera(camera: Camera): void {
    this.world.position.set(camera.x, camera.y);
    this.world.scale.set(camera.zoom);
    // Handles keep their size on screen.
    if (this.zoneEditing && this.zoneInteraction.selectedId) this.drawZones();
  }

  private idleCursor(): string {
    if (this.fogInteraction.active) return 'crosshair';
    if (this.tokenInteraction.combat && this.tokenInteraction.hasPlan) return 'crosshair';
    return this.zoneEditing ? 'default' : 'grab';
  }

  private drawZones(): void {
    const zones = this.zoneInteraction.displayZones();
    this.zones.show(
      zones,
      this.zoneEditing ? this.zoneInteraction.selectedId : null,
      this.camera.zoom,
      (this.mapSize?.width ?? 0) * 16,
      this.tokenInteraction.combat ? this.triggeredZones : [],
    );
  }

  /** The map in Units16. */
  private map16(): Size16 | null {
    return this.mapSize
      ? { width: this.mapSize.width * 16, height: this.mapSize.height * 16 }
      : null;
  }

  private readonly onResize = (): void => {
    this.camera.resize();
  };

  private readonly onWheel = (event: WheelEvent): void => {
    this.camera.wheel(event);
  };

  private readonly onDown = (event: FederatedPointerEvent): void => {
    // With a fog tool the left button draws; the middle button always pans. Without a tool the
    // left button pans too (tokens will claim left drags on themselves, step 7).
    if (event.button === 0 && this.fogInteraction.active && this.mapSize) {
      this.fogInteraction.down(event);
      return;
    }
    // In zone edit mode the left button works on zones; on the empty map it still pans.
    if (event.button === 0 && this.zoneEditing && this.mapSize && this.zoneInteraction.down(event))
      return;
    this.camera.down(event);
  };

  private readonly onMove = (event: FederatedPointerEvent): void => {
    if (!this.mapSize) return;
    if (this.tokenInteraction.hasDrag) {
      this.tokenInteraction.move(event);
      return;
    }
    if (this.zoneEditing && !this.camera.panning) {
      this.zoneInteraction.move(event);
      return;
    }
    if (this.fogInteraction.hasDrawing) {
      this.fogInteraction.move(event);
      return;
    }
    if (this.camera.panning) {
      this.camera.move(event);
      return;
    }
    this.fogInteraction.hover(event);
  };

  private readonly onUp = (event: FederatedPointerEvent): void => {
    if (this.tokenInteraction.hasDrag && event.button !== 0) return;
    if (this.zoneInteraction.hasDrag) {
      this.zoneInteraction.up(event);
      return;
    }
    if (this.tokenInteraction.up(event)) return;
    this.fogInteraction.up();
    this.camera.up(event);
  };

  cancelMovement(): void {
    this.tokenInteraction.cancel();
  }

  private readonly onCancel = (): void => {
    this.cancelMovement();
    if (this.zoneInteraction.cancel()) this.drawZones();
    this.fogInteraction.cancel();
    this.camera.cancel();
  };
}
