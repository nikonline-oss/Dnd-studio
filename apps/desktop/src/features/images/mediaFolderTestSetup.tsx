import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { mockIPC } from '@tauri-apps/api/mocks';
import { render } from '@testing-library/react';
import type { ReactNode } from 'react';
import { afterEach } from 'vitest';
import type {
  AssetDto,
  CampaignInfo,
  IntentEnvelope,
  LibraryFolderDto,
  PlaylistDto,
  RemoteInfo,
  Snapshot,
} from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';

export const id = (n: number) => `0190a000-0000-7000-8000-${n.toString(16).padStart(12, '0')}`;
export const hall: AssetDto = {
  id: id(50),
  usage: 'token',
  sha256: 'a'.repeat(64),
  mime: 'image/png',
  size_bytes: 10,
  original_name: 'Great hall.png',
  width: 800,
  height: 600,
  display_sha256: 'b'.repeat(64),
  thumbnail_sha256: 'c'.repeat(64),
  tiles: [],
  version: 1,
};
export const audio = (n: number, name: string, folderId: string | null = null): AssetDto => ({
  id: id(n),
  usage: 'audio',
  sha256: n.toString(16).padStart(64, '0'),
  mime: 'audio/ogg',
  size_bytes: 10,
  original_name: name,
  width: 0,
  height: 0,
  display_sha256: null,
  thumbnail_sha256: n.toString(16).padStart(64, '0'),
  tiles: [],
  version: 1,
  folder_id: folderId,
});
export const tavern: PlaylistDto = {
  id: id(40),
  name: 'Tavern',
  folder_id: null,
  tracks: [
    { asset_id: id(1), sha256: 'a'.repeat(64), mime: 'audio/ogg', title: 'Lute' },
    { asset_id: id(2), sha256: 'b'.repeat(64), mime: 'audio/ogg', title: 'Crowd' },
  ],
  version: 7,
};
interface Options {
  assets?: AssetDto[];
  playlists?: PlaylistDto[];
  folders?: LibraryFolderDto[];
  remote?: RemoteInfo | null;
  role?: CampaignInfo['role'];
  extra?: Partial<Snapshot>;
}
export function mountMedia(node: ReactNode, options: Options = {}) {
  let snapshot: Snapshot = {
    seq: 1,
    campaign: { name: 'C', description: '', version: 1 },
    maps: [],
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
    assets: options.assets ?? [hall],
    fog: [],
    combats: [],
    combatants: [],
    chat: [],
    library_folders: options.folders ?? [],
    playlists: options.playlists ?? [],
    ...options.extra,
  };
  const info: CampaignInfo = { name: 'C', path: '/c', user_id: id(99), role: options.role ?? 'gm' };
  const sent: IntentEnvelope[] = [],
    calls: string[] = [];
  let response: () => unknown = () => ({ status: 'accepted', seq: 2 });
  mockIPC((cmd, args) => {
    calls.push(cmd);
    if (cmd === 'get_snapshot') return snapshot;
    if (cmd === 'campaign_current') return info;
    if (cmd === 'remote_current') return options.remote ?? null;
    if (cmd === 'asset_import_images') return [];
    if (cmd === 'submit_intent') {
      sent.push((args as { envelope: IntentEnvelope }).envelope);
      return response();
    }
    throw new Error(`unexpected command ${cmd}`);
  });
  (
    window as unknown as { __TAURI_INTERNALS__: Record<string, unknown> }
  ).__TAURI_INTERNALS__.convertFileSrc = (hash: string) => `asset://${hash}`;
  const client = new QueryClient();
  const wrap = (node: ReactNode) => (
    <QueryClientProvider client={client}>{node}</QueryClientProvider>
  );
  const rendered = render(wrap(node));
  return {
    ...rendered,
    client,
    sent,
    calls,
    snapshot: () => snapshot,
    replaceSnapshot: (next: Snapshot) => {
      snapshot = next;
      client.setQueryData(['snapshot'], next);
    },
    renderNode: (next: ReactNode) => {
      rendered.rerender(wrap(next));
    },
    respondWith: (next: () => unknown) => {
      response = next;
    },
  };
}
afterEach(() => {
  useSelection.getState().reset();
});
