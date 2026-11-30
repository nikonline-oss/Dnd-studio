import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { mockIPC } from '@tauri-apps/api/mocks';
import { act, render, waitFor } from '@testing-library/react';
import { beforeEach } from 'vitest';
import { ZoneList } from './ZoneList';
import { useZoneTool } from './zoneTool';
import type { IntentEnvelope, IntentOutcome, Role, Snapshot, ZoneDto } from '@/shared/ipc/client';

export const zone = (id: string, name: string, patch: Partial<ZoneDto> = {}): ZoneDto => ({
  id,
  name,
  map_id: 'map',
  shape: { type: 'rect', x: 0, y: 0, width: 160, height: 160 },
  version: 7,
  ...patch,
});
export const altar = zone('altar', 'Altar');
export const crypt = zone('crypt', 'Crypt', {
  version: 11,
  color: 0x123456,
  occlusion: { sight: false, effect: true },
});
export const accepted: IntentOutcome = { status: 'accepted', seq: 2 };
export function deferred<T>() {
  let resolve: (value: T) => void = () => {};
  const promise = new Promise<T>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}
beforeEach(() => {
  useZoneTool.setState({
    drawing: { mode: 'new' },
    creating: false,
    editing: false,
    selected: null,
    ticked: [],
  });
});

/** A real QueryClient/IPC parent with controllable replies, snapshots and map props. */
export async function setupZoneList(
  options: {
    role?: Role;
    mapId?: string;
    zones?: ZoneDto[];
    respond?: () => unknown;
  } = {},
) {
  let mapId = options.mapId ?? 'map';
  let snapshot: Snapshot = {
    seq: 1,
    campaign: { name: 'C', description: '', version: 1 },
    maps: [],
    tokens: [],
    characters: [],
    users: [],
    journal: [],
    journal_folders: [],
    assets: [],
    fog: [],
    combats: [],
    combatants: [],
    chat: [],
    plugins: [],
    system_plugin: null,
    boards: [],
    board_nodes: [],
    board_edges: [],
    triggers: [],
    zones: options.zones ?? [altar, crypt],
  };
  const sent: IntentEnvelope[] = [];
  let respond = options.respond ?? (() => accepted);
  mockIPC((cmd, args) => {
    if (cmd === 'campaign_current')
      return { name: 'C', path: '/zones', user_id: 'u1', role: options.role ?? 'gm' };
    if (cmd === 'get_snapshot') return snapshot;
    if (cmd === 'submit_intent') {
      sent.push((args as { envelope: IntentEnvelope }).envelope);
      return respond();
    }
    throw Error('unexpected command ' + cmd);
  });
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false, staleTime: Infinity } },
  });
  const element = () => (
    <QueryClientProvider client={client}>
      <ZoneList mapId={mapId} />
    </QueryClientProvider>
  );
  const view = render(element());
  await waitFor(() => {
    if (client.isFetching()) throw Error('queries pending');
  });
  return {
    ...view,
    sent,
    client,
    snapshot: () => snapshot,
    respondWith: (next: () => unknown) => {
      respond = next;
    },
    replaceZones: (zones: ZoneDto[]) => {
      snapshot = { ...snapshot, seq: snapshot.seq + 1, zones };
      act(() => {
        client.setQueryData(['snapshot'], snapshot);
      });
    },
    changeMap: (next: string) => {
      mapId = next;
      view.rerender(element());
    },
  };
}
