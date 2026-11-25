import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { mockIPC } from '@tauri-apps/api/mocks';
import { render } from '@testing-library/react';
import { TriggerEditor } from './TriggerEditor';
import { queryKeys } from '@/shared/game/useGame';
import type { IntentEnvelope, Role, Snapshot } from '@/shared/ipc/client';

export function setupTriggerEditor(
  role: Role = 'gm',
  rejected = false,
  spent = false,
  options?: { onSubmit?: (envelope: IntentEnvelope) => unknown },
) {
  const trigger = {
    id: 'trigger',
    version: 3,
    fired: spent,
    fired_maps: spent ? ['map-a'] : [],
    definition: {
      name: 'Alarm',
      enabled: true,
      once: true,
      map_ids: ['map-a', 'map-b'],
      event: { type: 'manual' as const },
      tokens: [],
      condition: null,
      steps: [{ when: null, action: { type: 'chat' as const, text: 'Alarm!', gm_only: true } }],
    },
  };
  const snapshot: Snapshot = {
    seq: 1,
    campaign: { name: 'C', description: '', version: 1 },
    maps: ['map-a', 'map-b'].map((id) => ({
      id,
      name: id === 'map-a' ? 'Crypt' : 'Tower',
      background_asset_id: null,
      width: 100,
      height: 100,
      visible_to_players: false,
      version: 1,
      grid: { kind: 'square', cell_size: 10, offset_x: 0, offset_y: 0 },
    })),
    tokens: [],
    characters: [],
    users: [],
    journal: [],
    journal_folders: [],
    assets: [],
    plugins: [],
    system_plugin: null,
    boards: [{ id: 'board', name: 'Plot', sort_order: 0, visible_to_players: false, version: 1 }],
    board_nodes: [
      {
        id: 'card',
        board_id: 'board',
        content: { type: 'trigger', id: 'trigger' },
        x: 0,
        y: 0,
        width: 3200,
        height: 1600,
        visibility: 'gm',
        version: 1,
      },
    ],
    board_edges: [],
    zones: [],
    triggers: [trigger],
    fog: [],
    combats: [],
    combatants: [],
    chat: [],
  };
  let authoritative = snapshot;
  const sent: IntentEnvelope[] = [];
  mockIPC((command, args) => {
    if (command === 'campaign_current') return { name: 'C', path: '/c', user_id: 'gm', role };
    if (command === 'get_snapshot') return authoritative;
    if (command === 'submit_intent') {
      const envelope = (args as { envelope: IntentEnvelope }).envelope;
      sent.push(envelope);
      if (options?.onSubmit) return options.onSubmit(envelope);
      return rejected
        ? { status: 'rejected', reason: { code: 'invalid', field: 'condition' } }
        : { status: 'accepted', seq: 2 };
    }
    throw new Error(command);
  });
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <TriggerEditor triggerId="trigger" />
    </QueryClientProvider>,
  );
  return {
    sent,
    client,
    snapshot,
    trigger,
    updateSnapshot: (update: (current: Snapshot) => Snapshot) => {
      authoritative = update(authoritative);
      client.setQueryData(queryKeys.snapshot, authoritative);
    },
  };
}
