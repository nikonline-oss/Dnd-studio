import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { mockIPC } from '@tauri-apps/api/mocks';
import { render } from '@testing-library/react';
import type { ReactNode } from 'react';
import { afterEach, beforeEach, vi } from 'vitest';
import type { FogTool, TokenMove, ZoneEditCallbacks } from './MapScene';
import type { TokenView } from './TokenLayer';
import type {
  AssetDto,
  CampaignInfo,
  FogDto,
  FogOpKind,
  FogShape,
  IntentEnvelope,
  MapDto,
  Role,
  Snapshot,
  ZoneDto,
  ZoneShape,
} from '@/shared/ipc/client';
import { useActionAim } from '@/shared/state/actionAim';
import { useSelection } from '@/shared/state/selection';

// jsdom has no WebGL: the host hands over a fake app, the scene records what it is shown.
const scene = vi.hoisted(() => ({
  shown: [] as {
    map: string | null;
    background: string | null;
    fogOps: number | null;
    gmView: boolean;
  }[],
  tools: [] as (FogTool | null)[],
  combatMovement: [] as boolean[],
  onFog: null as ((kind: FogOpKind, shapes: FogShape[]) => void) | null,
  onMove: null as ((move: TokenMove) => void) | null,
  onSelect: null as ((id: string | null) => void) | null,
  onZone: null as ((shape: ZoneShape) => void) | null,
  zones: [] as ZoneDto[][],
  /** The zone selected when zones were last shown. */
  selectedZone: null as string | null,
  editing: [] as boolean[],
  zoneEdit: null as ZoneEditCallbacks | null,
  clearZoneOverride: vi.fn(),
  tokens: [] as TokenView[],
  /** canvasToMap returns the canvas point as is (scale 1, no pan). */
  showPluginArea: vi.fn(),
  showPluginRange: vi.fn(),
  showPluginEffects: vi.fn(),
  cancelMovement: vi.fn(),
  fit: vi.fn(),
  destroy: vi.fn(),
  loadError: null as ((error: unknown) => void) | null,
  rendererError: null as Error | null,
  deferredReady: false,
  ready: null as (() => void) | null,
  onConstruct: null as (() => void) | null,
  constructed: vi.fn(),
  logs: [] as unknown[],
}));
export { scene };

vi.mock('./MapScene', () => ({
  MapScene: class {
    constructor(
      _app: unknown,
      onLoadError: (error: unknown) => void,
      onFog: (kind: FogOpKind, shapes: FogShape[]) => void,
      onMove: (move: TokenMove) => void,
      onSelect: (id: string | null) => void,
      onZone: (shape: ZoneShape) => void,
      zoneEdit: ZoneEditCallbacks,
    ) {
      scene.zoneEdit = zoneEdit;
      scene.onSelect = onSelect;
      scene.onZone = onZone;
      scene.loadError = onLoadError;
      scene.onFog = onFog;
      scene.onMove = onMove;
      scene.constructed();
      scene.onConstruct?.();
    }
    showPluginArea = scene.showPluginArea;
    showPluginRange = scene.showPluginRange;
    cancelMovement = scene.cancelMovement;
    showPluginEffects = scene.showPluginEffects;
    setTokens(views: TokenView[]) {
      scene.tokens = views;
    }
    canvasToMap(x: number, y: number) {
      return { x, y };
    }
    show(map: MapDto | null, background: AssetDto | null, fog: FogDto | null, gmView: boolean) {
      scene.shown.push({
        map: map?.id ?? null,
        background: background?.id ?? null,
        fogOps: fog ? fog.ops.length : null,
        gmView,
      });
    }
    setTool(tool: FogTool | null) {
      scene.tools.push(tool);
    }
    setCombatMovement(on: boolean) {
      scene.combatMovement.push(on);
    }
    setZones(zones: ZoneDto[], selected: string | null) {
      scene.zones.push(zones);
      scene.selectedZone = selected;
    }
    setZoneEditing(on: boolean) {
      scene.editing.push(on);
    }
    zoneLabelOnCanvas() {
      return { x: 10, y: 20 };
    }
    clearZoneOverride = scene.clearZoneOverride;
    fit = scene.fit;
    destroy = scene.destroy;
  },
}));

vi.mock('@/shared/pixi/PixiHost', async () => {
  const { useEffect } = await import('react');
  return {
    PixiHost: ({
      onReady,
      onError,
    }: {
      onReady: (app: unknown) => () => void;
      onError?: (error: unknown) => void;
    }) => {
      useEffect(() => {
        if (scene.rendererError) {
          onError?.(scene.rendererError);
          return undefined;
        }
        let disposed = false;
        let release: (() => void) | undefined;
        const ready = () => {
          if (!disposed) release = onReady({});
        };
        scene.ready = ready;
        if (!scene.deferredReady) ready();
        return () => {
          disposed = true;
          release?.();
        };
        // eslint-disable-next-line react-hooks/exhaustive-deps
      }, []);
      return null;
    },
  };
});

export const id = (n: number) => `0190a000-0000-7000-8000-${n.toString().padStart(12, '0')}`;

export const map = (n: number, extra: Partial<MapDto> = {}): MapDto => ({
  id: id(n),
  name: `Map ${n}`,
  background_asset_id: null,
  width: 4000,
  height: 3000,
  grid: { kind: 'square', cell_size: 70, offset_x: 0, offset_y: 0 },
  visible_to_players: false,
  version: 2,
  ...extra,
});

export const asset: AssetDto = {
  id: id(50),
  usage: 'map',
  sha256: 'aa'.repeat(32),
  mime: 'image/png',
  size_bytes: 1,
  original_name: null,
  width: 4000,
  height: 3000,
  display_sha256: null,
  thumbnail_sha256: 'bb'.repeat(32),
  tiles: [],
  version: 1,
};

export function mountView(
  node: ReactNode,
  maps: MapDto[],
  role: Role = 'gm',
  fog: FogDto[] = [],
  extra: Partial<Snapshot> = {},
  options: { strictMode?: boolean } = {},
) {
  let snapshot: Snapshot = {
    seq: 1,
    campaign: { name: 'C', description: '', version: 1 },
    maps,
    tokens: [],
    characters: [],
    users: [],
    journal: [],
    journal_folders: [],
    plugins: [],
    system_plugin: null,
    boards: [],
    board_nodes: [],
    board_edges: [],
    zones: [],
    triggers: [],
    assets: [asset],
    fog,
    combats: [],
    combatants: [],
    chat: [],
    ...extra,
  };
  const info: CampaignInfo = { name: 'C', path: '/c', user_id: id(99), role };
  const sent: IntentEnvelope[] = [];
  let submitResponse: () => unknown = () => ({ status: 'accepted', seq: 2 });
  mockIPC((cmd, args) => {
    if (cmd === 'get_snapshot') return snapshot;
    if (cmd === 'campaign_current') return info;
    if (cmd === 'log_frontend') {
      scene.logs.push(args);
      return null;
    }
    if (cmd === 'submit_intent') {
      sent.push((args as { envelope: IntentEnvelope }).envelope);
      return submitResponse();
    }
    throw new Error(`unexpected command ${cmd}`);
  });
  const client = new QueryClient();
  const rendered = render(<QueryClientProvider client={client}>{node}</QueryClientProvider>, {
    reactStrictMode: options.strictMode ?? false,
  });
  return {
    sent,
    client,
    ...rendered,
    snapshot: () => snapshot,
    replaceSnapshot: (next: Snapshot) => {
      snapshot = next;
      client.setQueryData(['snapshot'], next);
    },
    respondWith: (response: () => unknown) => {
      submitResponse = response;
    },
  };
}

beforeEach(() => {
  scene.shown = [];
  scene.tools = [];
  scene.combatMovement = [];
  scene.onFog = null;
  scene.onMove = null;
  scene.tokens = [];
  scene.zones = [];
  scene.editing = [];
  scene.selectedZone = null;
  scene.rendererError = null;
  scene.deferredReady = false;
  scene.ready = null;
  scene.onConstruct = null;
  scene.constructed.mockClear();
  scene.logs = [];
  scene.clearZoneOverride.mockClear();
  scene.showPluginArea.mockClear();
  scene.showPluginRange.mockClear();
  scene.showPluginEffects.mockClear();
  scene.cancelMovement.mockClear();
  scene.fit.mockClear();
  scene.destroy.mockClear();
});

afterEach(() => {
  useActionAim.getState().setAim(null);
  useSelection.setState({ mapId: null, tokenId: null, inspect: 'map' });
});

export function setup(
  node: ReactNode,
  maps: MapDto[],
  role: Role = 'gm',
  fog: FogDto[] = [],
  extra: Partial<Snapshot> = {},
) {
  return mountView(node, maps, role, fog, extra).sent;
}
