import { QueryClient, QueryClientProvider, type QueryClientConfig } from '@tanstack/react-query';
import { mockIPC } from '@tauri-apps/api/mocks';
import { act, render, waitFor } from '@testing-library/react';
import type { ReactNode } from 'react';
import { CharacterList } from './CharacterList';
import type {
  CampaignInfo,
  CharacterDto,
  IntentEnvelope,
  IntentOutcome,
  Role,
  Snapshot,
} from '@/shared/ipc/client';

export const ME = '0190a000-0000-7000-8000-000000000001';
export const OTHER = '0190a000-0000-7000-8000-000000000002';
export const character = (patch: Partial<CharacterDto> = {}): CharacterDto => ({
  id: '0190a000-0000-7000-8000-0000000000c1',
  kind: 'pc',
  name: 'Aria',
  owner: ME,
  status: 'draft',
  sheet_json: '{"hp": 10}',
  version: 4,
  ...patch,
});
export const accepted: IntentOutcome = { status: 'accepted', seq: 2 };
export function deferred<T>() {
  let resolve: (value: T) => void = () => {};
  const promise = new Promise<T>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}
interface Options {
  role?: Role;
  characters?: CharacterDto[];
  node?: ReactNode;
  snapshot?: Partial<Snapshot>;
  ipcReply?: (cmd: string, args: unknown) => unknown;
  queryConfig?: QueryClientConfig;
  respond?: (envelope: IntentEnvelope) => unknown;
}

/** Real list/editor components and QueryClient; IPC responses and cache replacement are controlled. */
export function setupCharacters(options: Options = {}) {
  const role = options.role ?? 'gm';
  let snapshot: Snapshot = {
    seq: 1,
    campaign: { name: 'C', description: '', version: 1 },
    maps: [],
    tokens: [],
    characters: options.characters ?? [character()],
    users: [
      { id: ME, name: 'Me', role },
      { id: OTHER, name: 'Bob', role: 'player' },
    ],
    journal: [],
    journal_folders: [],
    plugins: [],
    system_plugin: null,
    boards: [],
    board_nodes: [],
    board_edges: [],
    zones: [],
    triggers: [],
    assets: [],
    fog: [],
    combats: [],
    combatants: [],
    chat: [],
    ...options.snapshot,
  };
  let info: CampaignInfo = { name: 'C', path: '/c', user_id: ME, role };
  let respond = options.respond ?? (() => accepted);
  const sent: IntentEnvelope[] = [];
  mockIPC((cmd, args) => {
    if (cmd === 'get_snapshot') return snapshot;
    if (cmd === 'campaign_current') return info;
    if (cmd === 'submit_intent') {
      const envelope = (args as { envelope: IntentEnvelope }).envelope;
      sent.push(envelope);
      return respond(envelope);
    }
    const reply = options.ipcReply?.(cmd, args);
    if (reply !== undefined) return reply;
    throw Error('unexpected command ' + cmd);
  });
  const client = new QueryClient(options.queryConfig);
  const element = (node: ReactNode) => (
    <QueryClientProvider client={client}>{node}</QueryClientProvider>
  );
  const view = render(element(options.node === undefined ? <CharacterList /> : options.node));
  return {
    ...view,
    client,
    sent,
    snapshot: () => snapshot,
    rerenderNode: (node: ReactNode) => {
      view.rerender(element(node));
    },
    replaceSnapshot: (patch: Partial<Snapshot>) => {
      snapshot = { ...snapshot, ...patch };
      act(() => {
        client.setQueryData(['snapshot'], snapshot);
      });
    },
    respondWith: (next: (envelope: IntentEnvelope) => unknown) => {
      respond = next;
    },
    replaceCharacters: (characters: CharacterDto[]) => {
      snapshot = { ...snapshot, seq: snapshot.seq + 1, characters };
      act(() => {
        client.setQueryData(['snapshot'], snapshot);
      });
    },
    replaceRole: (role: Role) => {
      info = { ...info, role };
      act(() => {
        client.setQueryData(['campaign'], info);
      });
    },
  };
}
export async function readyCharacters(options: Options = {}) {
  const f = setupCharacters({
    queryConfig: { defaultOptions: { queries: { retry: false, staleTime: Infinity } } },
    ...options,
  });
  await waitFor(() => {
    if (f.client.isFetching()) throw Error('queries pending');
  });
  return f;
}
