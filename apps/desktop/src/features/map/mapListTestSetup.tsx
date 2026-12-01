import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { mockIPC } from '@tauri-apps/api/mocks';
import { act, render, waitFor } from '@testing-library/react';
import type { ReactNode } from 'react';
import { MapList } from './MapList';
import type {
  AssetDto,
  CampaignInfo,
  IntentEnvelope,
  IntentOutcome,
  IpcError,
  MapImported,
  MapDto,
  RemoteInfo,
  Role,
  Snapshot,
} from '@/shared/ipc/client';

export const MAP_ID = '0190a000-0000-7000-8000-000000000001';
export const ASSET_ID = '0190a000-0000-7000-8000-000000000002';
export const THUMB = 'ee'.repeat(32);

export const asset: AssetDto = {
  id: ASSET_ID,
  usage: 'map',
  sha256: 'aa'.repeat(32),
  mime: 'image/png',
  size_bytes: 1234,
  original_name: 'crypt.png',
  width: 4000,
  height: 3000,
  display_sha256: null,
  thumbnail_sha256: THUMB,
  tiles: [],
  version: 1,
};

export const snapshot: Snapshot = {
  seq: 1,
  campaign: { name: 'C', description: '', version: 1 },
  maps: [
    {
      id: MAP_ID,
      name: 'Crypt',
      background_asset_id: ASSET_ID,
      width: 4000,
      height: 3000,
      grid: { kind: 'square', cell_size: 70, offset_x: 0, offset_y: 0 },
      visible_to_players: false,
      version: 3,
    },
  ],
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
  fog: [],
  combats: [],
  combatants: [],
  chat: [],
};

export interface Options {
  outcome?: IntentOutcome;
  role?: Role;
  imported?: MapImported | null | { error: IpcError };
  remote?: RemoteInfo | null | Promise<RemoteInfo | null>;
  maps?: MapDto[];
  submitResponse?: (envelope: IntentEnvelope) => unknown;
  importResponse?: () => unknown;
}

export function renderWithIpc(node: ReactNode, options: Options = {}) {
  const { outcome = { status: 'accepted', seq: 2 }, role = 'gm', imported = null } = options;
  let info: CampaignInfo = {
    name: 'C',
    path: '/c',
    user_id: '0190a000-0000-7000-8000-0000000000aa',
    role,
  };
  const sent: IntentEnvelope[] = [];
  let current = structuredClone(snapshot);
  if (options.maps) current.maps = options.maps;
  const commands: string[] = [];
  mockIPC((cmd, args) => {
    commands.push(cmd);
    if (cmd === 'get_snapshot') return current;
    if (cmd === 'campaign_current') return info;
    if (cmd === 'remote_current') return options.remote ?? null;
    if (cmd === 'submit_intent') {
      sent.push((args as { envelope: IntentEnvelope }).envelope);
      return options.submitResponse
        ? options.submitResponse(sent[sent.length - 1] as IntentEnvelope)
        : outcome;
    }
    if (cmd === 'asset_import_map') {
      if (options.importResponse) return options.importResponse();
      // eslint-disable-next-line @typescript-eslint/only-throw-error -- Tauri rejects with the plain error object
      if (imported && 'error' in imported) throw imported.error;
      return imported;
    }
    throw new Error(`unexpected command ${cmd}`);
  });
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  const view = render(<QueryClientProvider client={client}>{node}</QueryClientProvider>);
  return {
    ...view,
    client,
    replaceMaps: (maps: MapDto[]) => {
      current = { ...current, maps };
      act(() => {
        client.setQueryData(['snapshot'], current);
      });
    },
    replaceRole: (role: Role) => {
      info = { ...info, role };
      act(() => {
        client.setQueryData(['campaign'], info);
      });
    },
    sent,
    commands,
    get snapshot() {
      return current;
    },
    replaceSnapshot: (next: Snapshot) => {
      current = next;
      client.setQueryData(['snapshot'], next);
    },
  };
}

export const map = (patch: Partial<MapDto> = {}): MapDto => {
  const first = snapshot.maps[0];
  if (!first) throw Error('missing fixture map');
  return { ...first, ...patch };
};
export const accepted: IntentOutcome = { status: 'accepted', seq: 2 };
export function deferred<T>() {
  let resolve: (value: T) => void = () => {};
  const promise = new Promise<T>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}
export async function setupMapList(options: Options = {}) {
  const f = renderWithIpc(<MapList />, options);
  await waitFor(() => {
    if (f.client.isFetching()) throw Error('queries pending');
  });
  return f;
}
