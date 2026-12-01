import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { mockIPC } from '@tauri-apps/api/mocks';
import { act, render, waitFor } from '@testing-library/react';
import { vi } from 'vitest';
import type { ComponentProps } from 'react';
import { TemplateDialog } from './TemplateDialog';
import type {
  IntentEnvelope,
  IntentOutcome,
  PluginDto,
  Role,
  Snapshot,
  TriggerTemplateDto,
} from '@/shared/ipc/client';

export const template = (patch: Partial<TriggerTemplateDto> = {}): TriggerTemplateDto => ({
  id: 'template',
  name: { en: 'Template', ru: 'Шаблон' },
  description: '',
  params: [{ id: 'value', label: { en: 'Value', ru: 'Значение' }, kind: 'text' }],
  definition: {
    name: '{{value}}',
    enabled: true,
    once: false,
    event: { type: 'manual' },
    tokens: [],
    condition: null,
    steps: [{ when: null, action: { type: 'chat', text: '{{value}}', gm_only: true } }],
  },
  ...patch,
});
export const plugin = (templates = [template()]): PluginDto => ({
  id: 'plugin',
  kind: 'content',
  name: 'Plugin',
  version: '1',
  license: 'MIT',
  attribution: null,
  archive_sha256: 'a'.repeat(64),
  system: null,
  trigger_templates: templates,
});
export const accepted: IntentOutcome = { status: 'accepted', seq: 2 };
export function deferred<T>() {
  let resolve: (value: T) => void = () => {};
  const promise = new Promise<T>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}
export const elements: Partial<Snapshot> = {
  maps: [
    {
      id: 'map',
      name: 'Map',
      background_asset_id: null,
      width: 100,
      height: 100,
      visible_to_players: false,
      version: 1,
      grid: { kind: 'none', cell_size: 10, offset_x: 0, offset_y: 0 },
    },
  ],
  zones: [
    {
      id: 'zone',
      map_id: 'map',
      name: 'Altar',
      shape: { type: 'rect', x: 0, y: 0, width: 160, height: 160 },
      version: 1,
    },
  ],
  journal: [
    {
      id: 'journal',
      title: 'Journal',
      folder_id: null,
      sort_order: 0,
      visibility: 'gm',
      players_can_edit: false,
      author: null,
      version: 1,
    },
  ],
  tokens: [
    {
      id: 'token',
      map_id: 'map',
      character_id: null,
      asset_id: null,
      name: 'Token',
      x: 0,
      y: 0,
      rotation: 0,
      scale: 1,
      layer: 'tokens',
      visible: true,
      disposition: 'neutral',
      version: 1,
    },
  ],
  board_nodes: [
    {
      id: 'node',
      board_id: 'board',
      content: { type: 'note', markdown: 'Note' },
      x: 0,
      y: 0,
      width: 100,
      height: 100,
      visibility: 'gm',
      version: 1,
    },
  ],
};
type Props = ComponentProps<typeof TemplateDialog>;

/** A controlled host keeps the real dialog/ElementPicker and captures authoritative IPC calls. */
export async function setupTemplate(
  options: {
    role?: Role;
    templates?: TriggerTemplateDto[];
    snapshot?: Partial<Snapshot>;
    props?: Partial<Omit<Props, 'onClose'>>;
    respond?: (envelope: IntentEnvelope) => unknown;
  } = {},
) {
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
    plugins: [plugin(options.templates)],
    system_plugin: null,
    boards: [{ id: 'board', name: 'Board', sort_order: 0, visible_to_players: false, version: 1 }],
    board_nodes: [],
    board_edges: [],
    zones: [],
    triggers: [],
    ...elements,
    ...options.snapshot,
  };
  let respond = options.respond ?? (() => accepted),
    open = true;
  let props: Omit<Props, 'onClose'> & { onClose?: () => void } = {
    boardId: 'board',
    ...options.props,
  };
  const sent: IntentEnvelope[] = [];
  mockIPC((cmd, args) => {
    if (cmd === 'campaign_current')
      return { name: 'C', path: '/templates', user_id: 'gm', role: options.role ?? 'gm' };
    if (cmd === 'get_snapshot') return snapshot;
    if (cmd === 'submit_intent') {
      const envelope = (args as { envelope: IntentEnvelope }).envelope;
      sent.push(envelope);
      return respond(envelope);
    }
    throw Error('unexpected command ' + cmd);
  });
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false, staleTime: Infinity } },
  });
  const onClose = vi.fn(() => {
    open = false;
    view.rerender(element());
  });
  const element = () => (
    <QueryClientProvider client={client}>
      {open && <TemplateDialog {...props} onClose={props.onClose ?? onClose} />}
    </QueryClientProvider>
  );
  const view = render(element());
  await waitFor(() => {
    if (client.isFetching()) throw Error('queries pending');
  });
  return {
    ...view,
    client,
    sent,
    onClose,
    snapshot: () => snapshot,
    respondWith: (next: (envelope: IntentEnvelope) => unknown) => {
      respond = next;
    },
    replaceSnapshot: (patch: Partial<Snapshot>) => {
      snapshot = { ...snapshot, ...patch };
      act(() => {
        client.setQueryData(['snapshot'], snapshot);
      });
    },
    changeProps: (patch: Partial<Props>) => {
      props = { ...props, ...patch };
      view.rerender(element());
    },
  };
}
