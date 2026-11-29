import { QueryClient, QueryClientProvider, type QueryClientConfig } from '@tanstack/react-query';
import { mockIPC } from '@tauri-apps/api/mocks';
import { act, render, waitFor } from '@testing-library/react';
import { PluginsView } from './PluginsView';
import type {
  BundledPlugin,
  CampaignInfo,
  IntentEnvelope,
  IntentOutcome,
  PluginDto,
  RemoteInfo,
  Role,
  Snapshot,
} from '@/shared/ipc/client';

export const plugin = (id: string, kind: PluginDto['kind'], name: string): PluginDto => ({
  id,
  version: '0.1.0',
  kind,
  name: { ru: name, en: name },
  license: 'MIT',
  attribution: null,
  archive_sha256: 'a'.repeat(64),
  system: null,
});
export const BUNDLED: BundledPlugin[] = [
  { id: 'srd5', name: 'SRD 5.2', version: '0.1.0', kind: 'system', license: 'CC-BY-4.0' },
  { id: 'generic-d6', name: 'Generic 2d6', version: '0.1.0', kind: 'system', license: 'MIT' },
];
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
  info?: CampaignInfo;
  remote?: RemoteInfo | null;
  snapshot?: Snapshot;
  bundled?: BundledPlugin[];
  installResult?: IntentOutcome;
  queryConfig?: QueryClientConfig;
  respond?: (cmd: string, args: unknown) => unknown;
}

/** Public navigator under a real QueryClient; IPC replies/cache changes stay under test control. */
export function setupPluginNavigator(options: Options = {}) {
  const snapshot = options.snapshot ?? pluginSnapshot();
  const info = options.info ?? { name: 'C', path: '/c', user_id: 'u1', role: options.role ?? 'gm' };
  const sent: IntentEnvelope[] = [];
  const calls: { cmd: string; args: unknown }[] = [];
  const commands: string[] = [];
  mockIPC((cmd, args) => {
    calls.push({ cmd, args });
    commands.push(cmd);
    if (cmd === 'submit_intent') sent.push((args as { envelope: IntentEnvelope }).envelope);
    const custom = options.respond?.(cmd, args);
    if (custom !== undefined) return custom;
    switch (cmd) {
      case 'get_snapshot':
        return snapshot;
      case 'campaign_current':
        return info;
      case 'remote_current':
        return options.remote ?? null;
      case 'plugin_bundled':
        return options.bundled ?? BUNDLED;
      case 'plugin_install_file':
      case 'plugin_install_bundled':
      case 'plugin_install_bytes':
        return options.installResult ?? accepted;
      case 'submit_intent':
        return accepted;
      default:
        throw Error('unexpected command ' + cmd);
    }
  });
  const client = new QueryClient(options.queryConfig);
  const view = render(
    <QueryClientProvider client={client}>
      <PluginsView />
    </QueryClientProvider>,
  );
  return {
    ...view,
    snapshot,
    sent,
    calls,
    commands,
    client,
    replaceSnapshot: (next: Snapshot) => {
      act(() => {
        client.setQueryData(['snapshot'], next);
      });
    },
    replaceRemote: (next: RemoteInfo | null) => {
      act(() => {
        client.setQueryData(['remote'], next);
      });
    },
  };
}

export function pluginSnapshot(patch: Partial<Snapshot> = {}): Snapshot {
  return {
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
    plugins: [plugin('srd5', 'system', 'SRD 5.2'), plugin('dark', 'theme', 'Dark')],
    system_plugin: 'srd5',
    boards: [],
    board_nodes: [],
    board_edges: [],
    zones: [],
    triggers: [],
    ...patch,
  };
}

export async function readyNavigator(options: Options = {}) {
  const f = setupPluginNavigator({
    queryConfig: { defaultOptions: { queries: { retry: false, staleTime: Infinity } } },
    ...options,
  });
  await waitFor(() => {
    if (f.client.isFetching() !== 0) throw Error('queries pending');
  });
  return f;
}
