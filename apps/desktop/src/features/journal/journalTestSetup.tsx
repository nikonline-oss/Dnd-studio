import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { mockIPC } from '@tauri-apps/api/mocks';
import { render } from '@testing-library/react';
import type {
  CampaignInfo,
  IntentEnvelope,
  JournalEntryDto,
  JournalEntryMeta,
  Role,
  Snapshot,
} from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';
import { JournalEditor } from './JournalEditor';
export const meta = (patch: Partial<JournalEntryMeta>): JournalEntryMeta => ({
  id: 'x',
  folder_id: null,
  title: 'T',
  sort_order: 0,
  visibility: 'gm',
  players_can_edit: false,
  author: null,
  version: 1,
  ...patch,
});

export const entry: JournalEntryDto = {
  ...meta({ id: '0190a000-0000-7000-8000-0000000000e1', title: 'Gods', version: 3 }),
  markdown: '# Pantheon',
};

export function setupJournal(
  role: Role,
  e: JournalEntryDto = entry,
  options: {
    entryId?: string;
    entries?: JournalEntryDto[];
    snapshot?: Partial<Snapshot>;
    respond?: (envelope: IntentEnvelope) => unknown;
    missing?: boolean;
  } = {},
) {
  let info: CampaignInfo = {
    name: 'C',
    path: '/c',
    user_id: '0190a000-0000-7000-8000-000000000001',
    role,
  };
  const entries = new Map((options.entries ?? [e]).map((item) => [item.id, item]));
  const snapshot: Snapshot = {
    seq: 1,
    campaign: { name: 'C', description: '', version: 1 },
    maps: [],
    tokens: [],
    characters: [],
    users: [],
    journal: [...entries.values()],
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
  const sent: IntentEnvelope[] = [];
  const calls: { command: string; args: unknown }[] = [];
  let response = options.respond ?? (() => ({ status: 'accepted', seq: 9 }));
  mockIPC((cmd, args) => {
    calls.push({ command: cmd, args });
    if (cmd === 'journal_entry') {
      const { id } = args as { id: string };
      return options.missing ? null : (entries.get(id) ?? null);
    }
    if (cmd === 'campaign_current') return info;
    if (cmd === 'get_snapshot') return snapshot;
    if (cmd === 'compendium_list') return [{ plugin_id: 'rules', id: 'lore', name: 'Lore' }];
    if (cmd === 'compendium_entries') return { entries: [{ id: 'god', name: 'Zeus' }], total: 1 };
    if (cmd === 'submit_intent') {
      const envelope = (args as { envelope: IntentEnvelope }).envelope;
      sent.push(envelope);
      return response(envelope);
    }
    throw Error('unexpected command ' + cmd);
  });
  useSelection.getState().reset();
  useSelection.getState().openJournal(e.id);
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  const panel = (entryId?: string) => (
    <QueryClientProvider client={client}>
      <JournalEditor {...(entryId === undefined ? {} : { entryId })} />
    </QueryClientProvider>
  );
  const view = render(panel(options.entryId));
  return {
    ...view,
    sent,
    calls,
    client,
    respondWith: (next: typeof response) => {
      response = next;
    },
    replaceEntry: (next: JournalEntryDto) => {
      entries.set(next.id, next);
      client.setQueryData(['journal', next.id], next);
    },
    replaceRole: (role: Role) => {
      info = { ...info, role };
      client.setQueryData(['campaign'], info);
    },
    rerenderEntry: (entryId?: string) => {
      view.rerender(panel(entryId));
    },
  };
}
