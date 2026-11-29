import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { setupPluginNavigator } from './pluginNavigatorTestSetup';
import type { IntentOutcome, Role, RemoteInfo } from '@/shared/ipc/client';

function setup(
  role: Role = 'gm',
  remote: RemoteInfo | null = null,
  installResult: IntentOutcome = { status: 'accepted', seq: 2 },
) {
  return setupPluginNavigator({ role, remote, installResult });
}

describe('PluginsView', () => {
  it('shows an authoritative install rejection instead of silently treating it as success', async () => {
    setup('gm', null, { status: 'rejected', reason: { code: 'invalid', field: 'plugin' } });
    const bundled = await screen.findByRole('region', { name: 'Bundled' });
    await userEvent.click(within(bundled).getByRole('button', { name: 'Install' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('Invalid value');
  });

  it.each(['gm', 'co_gm'] as const)(
    'lets a connected %s install a bundled plugin without leaving the session',
    async (role) => {
      const { calls } = setup(role, {
        server: 'http://localhost',
        session_id: 's',
        session_name: 'C',
        role,
        hosted: true,
        status: { state: 'online' },
      });
      const bundled = await screen.findByRole('region', { name: 'Bundled' });
      await userEvent.click(within(bundled).getByRole('button', { name: 'Install' }));
      await waitFor(() => {
        expect(calls.some((c) => c.cmd === 'plugin_install_bundled')).toBe(true);
      });
      expect(screen.getByRole('button', { name: 'Install from file…' })).toBeInTheDocument();
    },
  );

  it.each(['player', 'spectator'] as const)(
    'keeps remote plugin management unavailable to %s',
    async (role) => {
      setup(role, {
        server: 'http://localhost',
        session_id: 's',
        session_name: 'C',
        role,
        hosted: false,
        status: { state: 'online' },
      });
      await screen.findByText('SRD 5.2');
      expect(screen.queryByRole('region', { name: 'Bundled' })).not.toBeInTheDocument();
      expect(screen.queryByRole('button', { name: 'Install from file…' })).not.toBeInTheDocument();
    },
  );

  it('lists plugins with the system and the unsigned trust level', async () => {
    setup();
    const list = await screen.findByRole('list', { name: 'Plugins' });
    const srd = (await within(list).findByText('SRD 5.2')).closest('li') as HTMLElement;
    expect(srd).toHaveAttribute('aria-current', 'true');
    expect(within(srd).getByText('Campaign system')).toBeInTheDocument();
    expect(within(list).getAllByText('Unsigned')).toHaveLength(2);
    // The active system cannot be uninstalled.
    expect(within(srd).queryByRole('button', { name: 'Uninstall' })).not.toBeInTheDocument();
  });

  it('installs a bundled plugin that is not installed yet', async () => {
    const { calls } = setup();
    const bundled = await screen.findByRole('region', { name: 'Bundled' });
    expect(within(bundled).queryByText('SRD 5.2')).not.toBeInTheDocument();
    await userEvent.click(within(bundled).getByRole('button', { name: 'Install' }));
    await waitFor(() => {
      expect(calls.find((c) => c.cmd === 'plugin_install_bundled')?.args).toEqual({
        id: 'generic-d6',
      });
    });
  });

  it('uninstalls after a second click', async () => {
    const { sent } = setup();
    const list = await screen.findByRole('list', { name: 'Plugins' });
    const dark = (await within(list).findByText('Dark')).closest('li') as HTMLElement;
    await userEvent.click(within(dark).getByRole('button', { name: 'Uninstall' }));
    expect(sent).toHaveLength(0);
    await userEvent.click(within(dark).getByRole('button', { name: 'Delete?' }));
    await waitFor(() => {
      expect(sent[0]?.intent).toEqual({ kind: 'uninstall_plugin', id: 'dark' });
    });
  });

  it('players only look', async () => {
    setup('player');
    await screen.findByText('SRD 5.2');
    expect(screen.queryByRole('button', { name: 'Install from file…' })).not.toBeInTheDocument();
    expect(screen.queryByRole('region', { name: 'Bundled' })).not.toBeInTheDocument();
  });
});

describe('plugin drop', () => {
  it('installs a dropped .dndplugin through the same path as the file dialog', async () => {
    const { calls, container } = setup();
    // Wait for the campaign and the plugin list: until then the view is not allowed to manage.
    await screen.findByText('SRD 5.2');
    const file = new File([new Uint8Array([80, 75, 3, 4])], 'pack.dndplugin');
    const target = container.firstElementChild as HTMLElement;
    fireEvent.drop(target, {
      dataTransfer: { types: ['Files'], files: [file], dropEffect: 'copy' },
    });
    await waitFor(() => {
      expect(calls.some((call) => call.cmd === 'plugin_install_bytes')).toBe(true);
    });
    const call = calls.find((entry) => entry.cmd === 'plugin_install_bytes');
    expect(call?.args).toMatchObject({ name: 'pack.dndplugin' });
  });

  it('ignores a dropped file that is not a plugin', async () => {
    const { calls, container } = setup();
    await screen.findByText('SRD 5.2');
    const file = new File([new Uint8Array([1, 2, 3])], 'notes.txt');
    const target = container.firstElementChild as HTMLElement;
    fireEvent.drop(target, {
      dataTransfer: { types: ['Files'], files: [file], dropEffect: 'copy' },
    });
    await new Promise((resolve) => setTimeout(resolve, 50));
    expect(calls.some((call) => call.cmd === 'plugin_install_bytes')).toBe(false);
  });
});
