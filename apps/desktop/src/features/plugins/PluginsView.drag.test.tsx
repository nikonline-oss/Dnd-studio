import { act, createEvent, fireEvent, screen, waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { accepted, deferred, pluginSnapshot, readyNavigator } from './pluginNavigatorTestSetup';
import type { IntentOutcome } from '@/shared/ipc/client';

describe('plugin navigator HTML file drop', () => {
  it('shows the hint only for Files and retains it when leaving into a child', async () => {
    const f = await readyNavigator({
      snapshot: pluginSnapshot({ plugins: [], system_plugin: null }),
    });
    const root = f.container.firstElementChild as HTMLElement;
    expect(root).toHaveStyle({ display: 'contents' });
    const text = createEvent.dragOver(root, {
      dataTransfer: { types: ['text/plain'], dropEffect: 'none' },
    });
    fireEvent(root, text);
    expect(text.defaultPrevented).toBe(false);
    expect(screen.getByText('No plugins installed')).toBeInTheDocument();
    const dataTransfer = { types: ['Files'], dropEffect: 'none' };
    const files = createEvent.dragOver(root, { dataTransfer });
    fireEvent(root, files);
    expect(files.defaultPrevented).toBe(true);
    expect(dataTransfer.dropEffect).toBe('copy');
    expect(screen.getByText('Drop a .dndplugin file to install it')).toBeInTheDocument();
    expect(screen.queryByText('No plugins installed')).not.toBeInTheDocument();
    const inside = createEvent.dragLeave(root);
    Object.defineProperty(inside, 'relatedTarget', {
      value: screen.getByRole('heading', { name: 'Plugins' }),
    });
    fireEvent(root, inside);
    expect(screen.getByText('Drop a .dndplugin file to install it')).toBeInTheDocument();
    const outside = createEvent.dragLeave(root);
    Object.defineProperty(outside, 'relatedTarget', { value: document.body });
    fireEvent(root, outside);
    expect(screen.queryByText('Drop a .dndplugin file to install it')).not.toBeInTheDocument();
    expect(screen.getByText('No plugins installed')).toBeInTheDocument();
  });
  it('selects the first matching extension case-insensitively and preserves exact bytes/name', async () => {
    const f = await readyNavigator();
    const bytes = [0, 1, 127, 128, 255];
    const first = new File([new Uint8Array(bytes)], 'Pack.DNDPLUGIN');
    const event = createEvent.drop(f.container.firstElementChild as HTMLElement, {
      dataTransfer: {
        files: [new File(['text'], 'notes.txt'), first, new File(['second'], 'second.dndplugin')],
      },
    });
    fireEvent(f.container.firstElementChild as HTMLElement, event);
    expect(event.defaultPrevented).toBe(true);
    await waitFor(() => {
      expect(f.calls.filter((c) => c.cmd === 'plugin_install_bytes')).toHaveLength(1);
    });
    expect(f.calls.find((c) => c.cmd === 'plugin_install_bytes')?.args).toEqual({
      name: 'Pack.DNDPLUGIN',
      bytes,
    });
    expect(f.sent).toHaveLength(0);
  });
  it('clears the hint on a non-plugin drop without installing', async () => {
    const f = await readyNavigator();
    const root = f.container.firstElementChild as HTMLElement;
    fireEvent.dragOver(root, { dataTransfer: { types: ['Files'], dropEffect: 'none' } });
    fireEvent.drop(root, { dataTransfer: { files: [new File(['x'], 'text.txt')] } });
    expect(screen.queryByText('Drop a .dndplugin file to install it')).not.toBeInTheDocument();
    expect(f.commands).not.toContain('plugin_install_bytes');
  });
  it.each(['player', 'spectator'] as const)('ignores dragover and drop by a %s', async (role) => {
    const f = await readyNavigator({ role });
    const root = f.container.firstElementChild as HTMLElement;
    const over = createEvent.dragOver(root, { dataTransfer: { types: ['Files'] } });
    fireEvent(root, over);
    const drop = createEvent.drop(root, {
      dataTransfer: { files: [new File(['x'], 'p.dndplugin')] },
    });
    fireEvent(root, drop);
    expect(over.defaultPrevented).toBe(false);
    expect(drop.defaultPrevented).toBe(false);
    expect(screen.queryByText('Drop a .dndplugin file to install it')).not.toBeInTheDocument();
    expect(f.commands).not.toContain('plugin_install_bytes');
  });
  it('preserves accepting another drop while installBytes is pending', async () => {
    const gate = deferred<IntentOutcome>();
    const f = await readyNavigator({
      respond: (cmd) => (cmd === 'plugin_install_bytes' ? gate.promise : undefined),
    });
    const root = f.container.firstElementChild as HTMLElement;
    for (const name of ['first.dndplugin', 'second.dndplugin']) {
      fireEvent.drop(root, { dataTransfer: { files: [new File(['x'], name)] } });
      await waitFor(() => {
        expect(
          f.calls.some(
            (c) => c.cmd === 'plugin_install_bytes' && (c.args as { name: string }).name === name,
          ),
        ).toBe(true);
      });
    }
    expect(f.calls.filter((c) => c.cmd === 'plugin_install_bytes')).toHaveLength(2);
    await act(async () => {
      gate.resolve(accepted);
      await gate.promise;
    });
  });
});
