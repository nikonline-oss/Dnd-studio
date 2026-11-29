import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { mockIPC } from '@tauri-apps/api/mocks';
import { render } from '@testing-library/react';
import type {
  CampaignInfo,
  CombatantDto,
  CombatDto,
  IntentEnvelope,
  Role,
  Snapshot,
  TokenDto,
} from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';
import { InitiativePanel } from './InitiativePanel';
export const ME = 'u-me';
export const id = (n: number) => `0190a000-0000-7000-8000-${n.toString().padStart(12, '0')}`;

export const token = (
  n: number,
  layer: TokenDto['layer'],
  character: string | null = null,
): TokenDto => ({
  id: id(n),
  map_id: id(1),
  character_id: character,
  asset_id: null,
  name: `Token ${n}`,
  x: 0,
  y: 0,
  rotation: 0,
  scale: 1,
  layer,
  visible: true,
  version: 1,
});

export const combatant = (n: number, initiative: number | null, character: string | null = null) =>
  ({
    id: id(100 + n),
    combat_id: id(50),
    token_id: id(n),
    character_id: character,
    name: n === 2 ? 'Mira' : `Goblin ${n}`,
    initiative,
    sort_order: n,
    version: 3,
  }) satisfies CombatantDto;

export const combat = (turn: string | null): CombatDto => ({
  id: id(50),
  map_id: id(1),
  round: 2,
  turn,
  version: 7,
});

export function setupInitiative(
  role: Role,
  combat: CombatDto | null,
  combatants: CombatantDto[] = [],
  options: { extra?: Partial<Snapshot>; scopeMapId?: string; noSelection?: boolean } = {},
) {
  let snapshot: Snapshot = {
    seq: 1,
    campaign: { name: 'C', description: '', version: 1 },
    maps: [
      {
        id: id(1),
        name: 'Crypt',
        background_asset_id: null,
        width: 100,
        height: 100,
        grid: { kind: 'square', cell_size: 70, offset_x: 0, offset_y: 0 },
        visible_to_players: true,
        version: 1,
      },
    ],
    tokens: [token(2, 'tokens', 'c-mira'), token(3, 'tokens'), token(4, 'background')],
    characters: [
      {
        id: 'c-mira',
        kind: 'pc',
        name: 'Mira',
        owner: ME,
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
    combats: combat ? [combat] : [],
    combatants,
    chat: [],
    ...options.extra,
  };
  let info: CampaignInfo = { name: 'C', path: '/c', user_id: ME, role };
  const sent: IntentEnvelope[] = [];
  let response: (envelope: IntentEnvelope) => unknown = () => ({ status: 'accepted', seq: 2 });
  mockIPC((cmd, args) => {
    if (cmd === 'get_snapshot') return snapshot;
    if (cmd === 'campaign_current') return info;
    if (cmd === 'submit_intent') {
      const envelope = (args as { envelope: IntentEnvelope }).envelope;
      sent.push(envelope);
      return response(envelope);
    }
    throw new Error(`unexpected command ${cmd}`);
  });
  useSelection.getState().reset();
  if (!options.noSelection) useSelection.getState().openMap(id(1));
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  const panel = (scopeMapId?: string) => (
    <QueryClientProvider client={client}>
      <InitiativePanel scopeMapId={scopeMapId} />
    </QueryClientProvider>
  );
  const view = render(panel(options.scopeMapId));
  return {
    ...view,
    sent,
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
    respondWith: (next: typeof response) => {
      response = next;
    },
    rerenderScope: (scopeMapId?: string) => {
      view.rerender(panel(scopeMapId));
    },
  };
}

export function setup(...args: Parameters<typeof setupInitiative>) {
  return setupInitiative(...args).sent;
}
