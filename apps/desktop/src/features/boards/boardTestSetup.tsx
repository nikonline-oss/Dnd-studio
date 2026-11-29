import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { mockIPC } from '@tauri-apps/api/mocks';
import { render, screen } from '@testing-library/react';
import { beforeAll } from 'vitest';
import { BoardList } from './BoardList';
import { BoardView } from './BoardView';
import type {
  BoardNodeDto,
  BoardDto,
  CampaignInfo,
  IntentEnvelope,
  MapDto,
  Role,
  Snapshot,
} from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';

export const id = (n: number) => `0190a000-0000-7000-8000-${n.toString(16).padStart(12, '0')}`;

const note = (n: number, text: string, visibility: BoardNodeDto['visibility']): BoardNodeDto => ({
  id: id(n),
  board_id: id(1),
  content: { type: 'note', markdown: text },
  x: 0,
  y: 0,
  width: 3200,
  height: 1600,
  visibility,
  version: 1,
});

export const crypt: MapDto = {
  id: id(20),
  name: 'Sunken Crypt',
  background_asset_id: null,
  width: 4000,
  height: 3000,
  grid: { kind: 'square', cell_size: 70, offset_x: 0, offset_y: 0 },
  visible_to_players: false,
  version: 1,
};

export const plot: BoardDto = {
  id: id(1),
  name: 'Plot',
  sort_order: 0,
  visible_to_players: true,
  version: 1,
};

export function setupBoard(
  role: Role,
  cancelImport = false,
  options: { listOnly?: boolean; extra?: Partial<Snapshot> } = {},
) {
  let snapshot: Snapshot = {
    seq: 1,
    campaign: { name: 'C', description: '', version: 1 },
    maps: [crypt],
    tokens: [],
    characters: [],
    users: [],
    journal: [],
    journal_folders: [],
    plugins: [],
    system_plugin: null,
    boards: [plot],
    board_nodes: [
      note(2, 'The missing mayor', 'players'),
      note(3, 'Secret passage', 'gm'),
      { ...note(4, '', 'gm'), content: { type: 'trigger', id: id(50) }, x: 6400 },
      { ...note(5, '', 'gm'), content: { type: 'link', target: { kind: 'map', id: crypt.id } } },
    ],
    board_edges: [],
    zones: [],
    triggers: [
      {
        id: id(50),
        definition: {
          name: 'Collapse',
          enabled: true,
          once: false,
          event: { type: 'manual' },
          tokens: [],
          condition: null,
          steps: [{ when: null, action: { type: 'reveal', target: { kind: 'node', id: id(3) } } }],
        },
        fired: false,
        version: 1,
      },
    ],
    assets: [],
    fog: [],
    combats: [],
    combatants: [],
    chat: [],
    ...options.extra,
  };
  let info: CampaignInfo = { name: 'C', path: '/c', user_id: id(99), role };
  const sent: IntentEnvelope[] = [];
  let response: () => unknown = () => ({ status: 'accepted', seq: 2 });
  mockIPC((cmd, args) => {
    if (cmd === 'get_snapshot') return snapshot;
    if (cmd === 'campaign_current') return info;
    if (cmd === 'remote_current') return null;
    if (cmd === 'asset_import_map')
      return cancelImport
        ? null
        : { map_id: id(200), downscaled: false, source_width: 800, source_height: 600 };
    if (cmd === 'submit_intent') {
      sent.push((args as { envelope: IntentEnvelope }).envelope);
      return response();
    }
    throw new Error(`unexpected command ${cmd}`);
  });
  const client = new QueryClient();
  const view = render(
    <QueryClientProvider client={client}>
      <BoardList />
      {!options.listOnly && <BoardView boardId={id(1)} />}
    </QueryClientProvider>,
  );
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
    respondWith: (next: () => unknown) => {
      response = next;
    },
  };
}

export function setup(role: Role, cancelImport = false) {
  return setupBoard(role, cancelImport).sent;
}

export function setupBoardList(role: Role = 'gm', extra: Partial<Snapshot> = {}) {
  useSelection.getState().reset();
  return setupBoard(role, false, { listOnly: true, extra });
}

// jsdom does not capture pointers.
beforeAll(() => {
  Element.prototype.setPointerCapture = () => undefined;
});

export async function boardSurface() {
  const text = await screen.findByText('Secret passage');
  return {
    card: text.closest('.board-card') as HTMLElement,
    canvas: screen.getByRole('application', { name: 'Board canvas' }),
  };
}
