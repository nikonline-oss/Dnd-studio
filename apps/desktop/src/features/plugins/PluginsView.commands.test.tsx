import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import {
  accepted,
  deferred,
  plugin,
  pluginSnapshot,
  readyNavigator,
} from './pluginNavigatorTestSetup';
import type { IntentOutcome } from '@/shared/ipc/client';

async function openRemoval() {
  fireEvent.contextMenu(screen.getByRole('button', { name: 'Dark' }));
  await userEvent.click(screen.getByRole('menuitem', { name: 'Uninstall' }));
  return screen.getByRole('alertdialog', { name: 'Uninstall' });
}

describe('plugin navigator commands', () => {
  it.each(['row', 'menu'])(
    'sets a different system using the %s action and preserves the envelope',
    async (source) => {
      const f = await readyNavigator({
        snapshot: pluginSnapshot({
          plugins: [plugin('srd5', 'system', 'SRD 5.2'), plugin('other', 'system', 'Other')],
        }),
      });
      if (source === 'menu') {
        fireEvent.contextMenu(screen.getByRole('button', { name: 'Other' }));
        await userEvent.click(screen.getByRole('menuitem', { name: 'Make it the system' }));
      } else await userEvent.click(screen.getByRole('button', { name: 'Make it the system' }));
      expect(f.sent).toHaveLength(1);
      expect(f.sent[0]).toMatchObject({
        expected_version: null,
        intent: { kind: 'set_system_plugin', id: 'other' },
      });
      expect(f.sent[0]?.intent_id).toMatch(/^[\da-f]{8}-[\da-f]{4}-7/);
      expect(screen.queryByRole('menu')).not.toBeInTheDocument();
    },
  );
  it.each(['cancel', 'Escape'])(
    'dismisses context uninstall with %s without submitting',
    async (action) => {
      const f = await readyNavigator();
      const dialog = await openRemoval();
      expect(within(dialog).getByRole('button', { name: 'Delete?' })).toHaveFocus();
      if (action === 'Escape') await userEvent.keyboard('{Escape}');
      else await userEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }));
      expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
      expect(f.sent).toHaveLength(0);
    },
  );
  it('closes context confirmation immediately after submit even while the request is pending', async () => {
    const gate = deferred<IntentOutcome>();
    const f = await readyNavigator({
      respond: (cmd) => (cmd === 'submit_intent' ? gate.promise : undefined),
    });
    const dialog = await openRemoval();
    await userEvent.click(within(dialog).getByRole('button', { name: 'Delete?' }));
    expect(f.sent[0]?.intent).toEqual({ kind: 'uninstall_plugin', id: 'dark' });
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Install from file…' })).toBeDisabled();
    await act(async () => {
      gate.resolve(accepted);
      await gate.promise;
    });
  });
  it('preserves the armed row ConfirmButton across snapshot reorder/version updates', async () => {
    const f = await readyNavigator();
    const dark = screen.getByRole('button', { name: 'Dark' }).closest('li');
    if (!dark) throw Error('missing row');
    await userEvent.click(within(dark).getByRole('button', { name: 'Uninstall' }));
    expect(within(dark).getByRole('button', { name: 'Delete?' })).toHaveFocus();
    f.replaceSnapshot({
      ...f.snapshot,
      seq: 2,
      plugins: [...f.snapshot.plugins].reverse().map((p) => ({ ...p, version: '0.2.0' })),
    });
    await waitFor(() => {
      expect(dark.parentElement?.firstElementChild).toBe(dark);
    });
    const same = screen.getByRole('button', { name: 'Dark' }).closest('li');
    expect(same).toBe(dark);
    await userEvent.click(within(dark).getByRole('button', { name: 'Delete?' }));
    expect(f.sent).toHaveLength(1);
    expect(f.sent[0]?.intent).toEqual({ kind: 'uninstall_plugin', id: 'dark' });
  });
  it('disarms row confirmation on blur without uninstalling', async () => {
    const f = await readyNavigator();
    const dark = screen.getByRole('button', { name: 'Dark' }).closest('li');
    if (!dark) throw Error('missing row');
    await userEvent.click(within(dark).getByRole('button', { name: 'Uninstall' }));
    await userEvent.click(screen.getByRole('button', { name: 'Dark' }));
    expect(within(dark).getByRole('button', { name: 'Uninstall' })).toBeInTheDocument();
    expect(f.sent).toHaveLength(0);
  });
  it('protects a newly active system from an already opened context confirmation', async () => {
    const f = await readyNavigator();
    await openRemoval();
    f.replaceSnapshot({ ...f.snapshot, system_plugin: 'dark' });
    await waitFor(() => {
      expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
    });
    expect(f.sent).toHaveLength(0);
  });
  it('preserves file-dialog cancellation without errors or game intents', async () => {
    const f = await readyNavigator({
      respond: (cmd) => (cmd === 'plugin_install_file' ? null : undefined),
    });
    await userEvent.click(screen.getByRole('button', { name: 'Install from file…' }));
    await waitFor(() => {
      expect(f.commands).toContain('plugin_install_file');
      expect(screen.getByRole('button', { name: 'Install from file…' })).toBeEnabled();
    });
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    expect(f.sent).toHaveLength(0);
  });
  it('preserves the two file-error locations and the separate bytes/file error priority', async () => {
    const f = await readyNavigator({
      respond: (cmd) =>
        cmd === 'plugin_install_file'
          ? { status: 'rejected', reason: { code: 'invalid', field: 'plugin' } }
          : cmd === 'plugin_install_bytes'
            ? { status: 'rejected', reason: { code: 'not_found', entity: 'plugin' } }
            : undefined,
    });
    await userEvent.click(screen.getByRole('button', { name: 'Install from file…' }));
    await waitFor(() => {
      expect(screen.getAllByRole('alert')).toHaveLength(2);
    });
    // The alert shows the message and, beneath it, the details with the stable code.
    for (const alert of screen.getAllByRole('alert')) {
      expect(alert.textContent).toContain('Invalid value');
      expect(alert.textContent).toContain('Error code: invalid');
    }
    const file = new File([new Uint8Array([1])], 'bad.dndplugin');
    fireEvent.drop(f.container.firstElementChild as HTMLElement, {
      dataTransfer: { files: [file] },
    });
    await waitFor(() => {
      expect(screen.getAllByRole('alert')[0]).toHaveTextContent('Not found');
    });
    expect(screen.getAllByRole('alert')[1]).toHaveTextContent('Invalid value');
  });
  it.each([
    'submit_intent',
    'plugin_install_bundled',
    'plugin_install_file',
    'plugin_install_bytes',
  ])('blocks button/menu writes and refresh while %s is pending', async (cmd) => {
    const gate = deferred<IntentOutcome>();
    const f = await readyNavigator({
      respond: (current) => (current === cmd ? gate.promise : undefined),
    });
    if (cmd === 'submit_intent') {
      const dialog = await openRemoval();
      await userEvent.click(within(dialog).getByRole('button', { name: 'Delete?' }));
    } else if (cmd === 'plugin_install_bundled')
      await userEvent.click(
        within(screen.getByRole('region', { name: 'Bundled' })).getByRole('button', {
          name: 'Install',
        }),
      );
    else if (cmd === 'plugin_install_file')
      await userEvent.click(screen.getByRole('button', { name: 'Install from file…' }));
    else
      fireEvent.drop(f.container.firstElementChild as HTMLElement, {
        dataTransfer: { files: [new File(['abc'], 'p.dndplugin')] },
      });
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Install from file…' })).toBeDisabled();
    });
    fireEvent.contextMenu(screen.getByRole('button', { name: 'Dark' }), {
      clientX: 25,
      clientY: 35,
    });
    expect(screen.getByRole('menu')).toHaveStyle({ left: '25px', top: '35px' });
    for (const item of screen.getAllByRole('menuitem')) expect(item).toBeDisabled();
    await act(async () => {
      gate.resolve(accepted);
      await gate.promise;
    });
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Install from file…' })).toBeEnabled();
    });
  });
  it('builds bundled context actions in order, targets the clicked id and refreshes once', async () => {
    const f = await readyNavigator();
    const region = screen.getByRole('region', { name: 'Bundled' });
    fireEvent.contextMenu(within(region).getByText('Generic 2d6'), { clientX: 10, clientY: 20 });
    expect(screen.getAllByRole('menuitem').map((x) => x.textContent)).toEqual([
      'Install',
      'Install from file…',
      'Refresh',
    ]);
    await userEvent.click(screen.getByRole('menuitem', { name: 'Install' }));
    expect(f.calls.find((c) => c.cmd === 'plugin_install_bundled')?.args).toEqual({
      id: 'generic-d6',
    });
    fireEvent.contextMenu(screen.getByRole('list', { name: 'Plugins' }));
    const before = f.commands.filter((c) => c === 'plugin_bundled').length;
    await userEvent.click(screen.getByRole('menuitem', { name: 'Refresh' }));
    await waitFor(() => {
      expect(f.commands.filter((c) => c === 'plugin_bundled')).toHaveLength(before + 1);
    });
    expect(screen.queryByRole('menu')).not.toBeInTheDocument();
  });
});
