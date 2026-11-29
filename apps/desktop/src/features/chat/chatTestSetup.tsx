import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { mockIPC } from '@tauri-apps/api/mocks';
import { render } from '@testing-library/react';
import type {
  CampaignInfo,
  ChatMessageDto,
  IntentEnvelope,
  Role,
  Snapshot,
} from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';
import { ChatPanel } from './ChatPanel';
export const ME = '0190a000-0000-7000-8000-000000000001';

export const rollMessage: ChatMessageDto = {
  id: '0190a000-0000-7000-8000-0000000000a1',
  kind: 'roll',
  sender: null,
  sender_name: 'Aria',
  body: '1d20 adv + 3',
  roll: {
    expression: 'd20 adv+3',
    terms: [
      {
        negative: false,
        notation: 'd20 adv',
        subtotal: 17,
        dice: [
          { value: 17, kept: true },
          { value: 4, kept: false },
        ],
      },
      { negative: false, notation: '3', subtotal: 3, dice: [] },
    ],
    total: 20,
  },
  system: null,
  visibility: 'gm',
  at_ms: 1_760_000_000_000,
};

export const systemMessage: ChatMessageDto = {
  ...rollMessage,
  id: '0190a000-0000-7000-8000-0000000000a2',
  kind: 'system',
  sender_name: '',
  body: '',
  roll: null,
  visibility: 'all',
  system: { code: 'character_approved', name: 'Aria' },
};

export function setupChat(
  role: Role,
  chat: ChatMessageDto[] = [],
  history: (before: string | null, limit: number) => Promise<ChatMessageDto[]> = () =>
    Promise.resolve([]),
  characters: Snapshot['characters'] = [],
  extra: Partial<Snapshot> = {},
) {
  useSelection.getState().reset();
  let snapshot: Snapshot = {
    seq: 1,
    campaign: { name: 'C', description: '', version: 1 },
    maps: [],
    tokens: [],
    characters,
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
    assets: [],
    fog: [],
    combats: [],
    combatants: [],
    chat,
    ...extra,
  };
  let info: CampaignInfo = { name: 'C', path: '/c', user_id: ME, role };
  const sent: IntentEnvelope[] = [];
  let response: () => unknown = () => ({ status: 'accepted', seq: 2 });
  const calls: string[] = [];
  mockIPC((cmd, args) => {
    calls.push(cmd);
    if (cmd === 'get_snapshot') return snapshot;
    if (cmd === 'campaign_current') return info;
    if (cmd === 'roll_statistics') return [];
    if (cmd === 'chat_history') {
      const { before, limit } = args as { before: string | null; limit: number };
      return history(before, limit);
    }
    if (cmd === 'submit_intent') {
      sent.push((args as { envelope: IntentEnvelope }).envelope);
      return response();
    }
    throw new Error(`unexpected command ${cmd}`);
  });
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  const view = render(
    <QueryClientProvider client={client}>
      <ChatPanel />
    </QueryClientProvider>,
  );
  return {
    ...view,
    sent,
    calls,
    client,
    get snapshot() {
      return snapshot;
    },
    replaceSnapshot: (next: Snapshot) => {
      snapshot = next;
      client.setQueryData(['snapshot'], next);
    },
    replaceRole: (role: Role) => {
      info = { ...info, role };
      client.setQueryData(['campaign'], info);
    },
    respondWith: (next: () => unknown) => {
      response = next;
    },
  };
}

export function renderChat(...args: Parameters<typeof setupChat>) {
  return setupChat(...args).sent;
}
