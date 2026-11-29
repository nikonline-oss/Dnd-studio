import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { mockIPC } from '@tauri-apps/api/mocks';
import { render } from '@testing-library/react';
import type { ReactNode } from 'react';
import { afterEach } from 'vitest';
import type {
  CampaignInfo,
  IntentEnvelope,
  Snapshot,
  TokenDto,
  TokenField,
} from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';

export const token: TokenDto = {
  id: 't1',
  map_id: 'm1',
  character_id: 'c1',
  asset_id: null,
  name: 'Restless Knight',
  x: 0,
  y: 0,
  rotation: 0,
  scale: 1,
  layer: 'tokens',
  visible: true,
  version: 4,
};
interface Options {
  role?: CampaignInfo['role'];
  linked?: boolean;
  fields?: TokenField[];
  token?: TokenDto;
  extra?: Partial<Snapshot>;
}
export function mountInspector(node: ReactNode, options: Options = {}) {
  const selectedToken =
    options.token ?? (options.linked === false ? { ...token, character_id: null } : token);
  let snapshot: Snapshot = {
    seq: 1,
    campaign: { name: 'C', description: '', version: 1 },
    maps: [],
    tokens: [selectedToken],
    characters: [
      {
        id: 'c1',
        kind: 'npc',
        name: 'Knight',
        owner: null,
        status: 'active',
        sheet_json: '{}',
        version: 1,
      },
    ],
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
    chat: [],
    ...(options.fields
      ? { token_inspector: [{ token: selectedToken.id, fields: options.fields }] }
      : {}),
    ...options.extra,
  };
  const info: CampaignInfo = { name: 'C', path: '/c', user_id: 'u1', role: options.role ?? 'gm' };
  const sent: IntentEnvelope[] = [];
  let response: () => unknown = () => ({ status: 'accepted', seq: 2 });
  mockIPC((cmd, args) => {
    if (cmd === 'get_snapshot') return snapshot;
    if (cmd === 'campaign_current') return info;
    if (cmd === 'submit_intent') {
      sent.push((args as { envelope: IntentEnvelope }).envelope);
      return response();
    }
    throw new Error(`unexpected command ${cmd}`);
  });
  useSelection.getState().selectToken(selectedToken.id);
  const client = new QueryClient();
  const view = render(<QueryClientProvider client={client}>{node}</QueryClientProvider>);
  return {
    ...view,
    client,
    sent,
    snapshot: () => snapshot,
    replaceSnapshot: (next: Snapshot) => {
      snapshot = next;
      client.setQueryData(['snapshot'], next);
    },
    respondWith: (next: () => unknown) => {
      response = next;
    },
  };
}
afterEach(() => {
  useSelection.getState().reset();
});
