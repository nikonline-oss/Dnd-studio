import { act, fireEvent, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { plugin, pluginSnapshot, readyNavigator } from './pluginNavigatorTestSetup';
import type { RemoteInfo, Role } from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';
import { defaultSettings, useSettings } from '@/shared/settings/settings';

const reconnecting = { state: 'reconnecting', attempt: 2, retry_in_ms: 100 } as const;
export const remoteInfo = (
  role: Role,
  hosted: boolean,
  status: RemoteInfo['status'],
): RemoteInfo => ({
  server: 'http://localhost',
  session_id: 's',
  session_name: 'C',
  role,
  hosted,
  status,
});
afterEach(() => {
  useSettings.setState(defaultSettings);
  useSelection.getState().reset();
  localStorage.clear();
});

describe('plugin navigator availability', () => {
  it.each([
    ['gm', null, true],
    ['co_gm', null, true],
    ['player', null, false],
    ['spectator', null, false],
    ['gm', remoteInfo('gm', false, { state: 'online' }), true],
    ['co_gm', remoteInfo('co_gm', true, reconnecting), true],
    ['gm', remoteInfo('gm', false, reconnecting), false],
    ['gm', remoteInfo('gm', true, { state: 'connecting' }), false],
    ['gm', remoteInfo('gm', true, { state: 'closed', reason: 'offline' }), false],
    ['player', remoteInfo('player', true, reconnecting), false],
  ] as const)('preserves %s permissions for remote %j', async (role, remote, manages) => {
    const f = await readyNavigator({ role, remote });
    expect(screen.queryByRole('button', { name: 'Install from file…' }) !== null).toBe(manages);
    expect(screen.queryByRole('region', { name: 'Bundled' }) !== null).toBe(manages);
    fireEvent.contextMenu(screen.getByRole('button', { name: 'Dark' }));
    expect(screen.queryByRole('menuitem', { name: 'Uninstall' }) !== null).toBe(manages);
    expect(screen.getByRole('menuitem', { name: 'Refresh' })).toBeEnabled();
    expect(f.commands).toContain('plugin_bundled');
    expect(f.sent).toHaveLength(0);
  });
  it('reacts to remote cache updates without resetting the navigator', async () => {
    const f = await readyNavigator();
    f.replaceRemote(remoteInfo('gm', false, reconnecting));
    expect(await screen.findByText('Connect to the server to manage plugins.')).toBeInTheDocument();
    expect(screen.queryByRole('region', { name: 'Bundled' })).not.toBeInTheDocument();
    f.replaceRemote(remoteInfo('gm', true, reconnecting));
    expect(await screen.findByRole('region', { name: 'Bundled' })).toBeInTheDocument();
  });
  it('filters bundled packages by the pair id/version and uses localized labels', async () => {
    const f = await readyNavigator({
      bundled: [
        { id: 'srd5', name: 'same', version: '0.1.0', kind: 'system', license: 'MIT' },
        {
          id: 'srd5',
          name: { en: 'New rules', ru: 'Правила' },
          version: '0.2.0',
          kind: 'system',
          license: 'MIT',
        },
      ],
    });
    const bundled = screen.getByRole('region', { name: 'Bundled' });
    expect(within(bundled).queryByText('same')).not.toBeInTheDocument();
    expect(within(bundled).getByText('New rules')).toBeInTheDocument();
    await userEvent.click(within(bundled).getByRole('button', { name: 'Install' }));
    expect(f.calls.find((c) => c.cmd === 'plugin_install_bundled')?.args).toEqual({ id: 'srd5' });
  });
  it('shows empty hint and no count when no plugins are installed', async () => {
    const f = await readyNavigator({
      snapshot: pluginSnapshot({ plugins: [], system_plugin: null }),
      bundled: [],
    });
    expect(screen.getByText('No plugins installed')).toBeInTheDocument();
    expect(f.container.querySelector('.nav-count')).toBeNull();
    expect(screen.queryByRole('region', { name: 'Bundled' })).not.toBeInTheDocument();
  });
  it('allows a player to select/reset a valid local palette without a game command', async () => {
    const theme = {
      ...plugin('forest', 'theme', 'Forest'),
      theme: { light: { '--color-bg': '#abc' }, dark: {} },
    };
    const f = await readyNavigator({
      role: 'player',
      snapshot: pluginSnapshot({ plugins: [theme], system_plugin: null }),
    });
    await userEvent.click(screen.getByRole('button', { name: 'Use palette on this device' }));
    expect(useSettings.getState().themePluginId).toBe('forest');
    expect(screen.getByRole('button', { name: 'Use default palette' })).toHaveAttribute(
      'aria-pressed',
      'true',
    );
    fireEvent.contextMenu(screen.getByRole('button', { name: 'Forest' }));
    await userEvent.click(screen.getByRole('menuitem', { name: 'Use default palette' }));
    expect(useSettings.getState().themePluginId).toBeNull();
    expect(f.sent).toHaveLength(0);
    expect(f.commands.filter((c) => c.startsWith('plugin_install'))).toEqual([]);
    act(() => {
      useSettings.getState().update({ themePluginId: 'forest' });
    });
    expect(screen.getByRole('button', { name: 'Use default palette' })).toBeInTheDocument();
  });
});
