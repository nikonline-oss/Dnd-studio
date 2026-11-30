import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { accepted, altar, crypt, deferred, setupZoneList } from './zoneListTestSetup';
import { useZoneTool } from './zoneTool';
import type { IntentOutcome } from '@/shared/ipc/client';

async function rename(source: 'inline' | 'context') {
  if (source === 'inline') fireEvent.doubleClick(screen.getByText('Altar'));
  else {
    fireEvent.contextMenu(screen.getByText('Altar'));
    await userEvent.click(screen.getByRole('menuitem', { name: 'Rename zone' }));
  }
  return screen.getByRole('textbox', { name: 'Rename zone' });
}
async function saveRename(source: 'inline' | 'context', input: HTMLElement) {
  if (source === 'inline') fireEvent.keyDown(input, { key: 'Enter' });
  else await userEvent.click(screen.getByRole('button', { name: 'Save' }));
}

describe('zone list versioned commands', () => {
  it.each([
    ['inline', '  Shrine  ', 'Shrine'],
    ['context', '  Shrine  ', 'Shrine'],
    ['inline', 'Altar', null],
    ['context', 'Altar', 'Altar'],
    ['inline', '   ', null],
    ['context', '   ', null],
  ] as const)('preserves rename rules %s/%j', async (source, text, expected) => {
    const f = await setupZoneList();
    const input = await rename(source);
    expect(input).toHaveAttribute('maxlength', '200');
    fireEvent.change(input, { target: { value: text } });
    await saveRename(source, input);
    if (expected === null) expect(f.sent).toHaveLength(0);
    else {
      await waitFor(() => {
        expect(f.sent).toHaveLength(1);
      });
      expect(f.sent[0]).toMatchObject({
        expected_version: 7,
        intent: { kind: 'update_zone', id: 'altar', name: expected, shape: null },
      });
      expect(f.sent[0]?.intent).not.toHaveProperty('label');
    }
    expect(screen.queryByRole('textbox', { name: 'Rename zone' }) !== null).toBe(
      source === 'context' && text.trim() === '',
    );
  });
  it.each(['inline', 'context'] as const)('cancels %s rename without a write', async (source) => {
    const f = await setupZoneList();
    const input = await rename(source);
    fireEvent.change(input, { target: { value: 'discard' } });
    if (source === 'inline') fireEvent.keyDown(input, { key: 'Escape' });
    else await userEvent.click(screen.getByText('Cancel', { selector: 'button' }));
    expect(screen.queryByRole('textbox', { name: 'Rename zone' })).not.toBeInTheDocument();
    expect(f.sent).toHaveLength(0);
  });
  it.each(['inline', 'context'] as const)(
    'keeps dirty %s rename across snapshots and uses its original version policy',
    async (source) => {
      const f = await setupZoneList();
      const input = await rename(source);
      fireEvent.change(input, { target: { value: 'draft' } });
      f.replaceZones([{ ...altar, name: 'remote', version: 20 }, crypt]);
      await waitFor(() => {
        expect(screen.getByRole('checkbox', { name: 'Tick remote' })).toBeInTheDocument();
      });
      expect(screen.getByRole('textbox', { name: 'Rename zone' })).toBe(input);
      expect(input).toHaveValue('draft');
      await saveRename(source, input);
      await waitFor(() => {
        expect(f.sent).toHaveLength(1);
      });
      expect(f.sent[0]).toMatchObject({
        expected_version: source === 'inline' ? 20 : 7,
        intent: { kind: 'update_zone', id: 'altar', name: 'draft', shape: null },
      });
    },
  );
  it.each(['row', 'context'] as const)(
    'confirms %s deletion once using the selected version',
    async (source) => {
      const f = await setupZoneList();
      const row = screen.getByText('Altar').closest('li');
      if (!row) throw Error('missing row');
      if (source === 'row')
        await userEvent.click(within(row).getByRole('button', { name: 'Delete zone' }));
      else {
        fireEvent.contextMenu(screen.getByText('Altar'));
        await userEvent.click(screen.getByRole('menuitem', { name: 'Delete zone' }));
      }
      expect(f.sent).toHaveLength(0);
      await userEvent.click(screen.getByRole('button', { name: 'Delete?' }));
      await waitFor(() => {
        expect(f.sent).toHaveLength(1);
      });
      expect(f.sent[0]).toMatchObject({
        expected_version: 7,
        intent: { kind: 'delete_zone', id: 'altar' },
      });
    },
  );
  it('preserves armed row confirmation after reorder and uses the fresh version', async () => {
    const f = await setupZoneList();
    const row = screen.getByText('Altar').closest('li');
    if (!row) throw Error('missing row');
    await userEvent.click(within(row).getByRole('button', { name: 'Delete zone' }));
    f.replaceZones([crypt, { ...altar, version: 22 }]);
    await waitFor(() => {
      expect(row.parentElement?.lastElementChild).toBe(row);
    });
    expect(within(row).getByRole('button', { name: 'Delete?' })).toHaveFocus();
    await userEvent.click(within(row).getByRole('button', { name: 'Delete?' }));
    expect(f.sent[0]?.expected_version).toBe(22);
  });
  it('keeps context deletion captured across snapshot and map changes and permits cancellation', async () => {
    const f = await setupZoneList();
    fireEvent.contextMenu(screen.getByText('Altar'));
    await userEvent.click(screen.getByRole('menuitem', { name: 'Delete zone' }));
    f.replaceZones([{ ...altar, version: 22 }, crypt]);
    f.changeMap('other');
    await userEvent.click(screen.getByRole('button', { name: 'Delete?' }));
    expect(f.sent[0]?.expected_version).toBe(7);
    f.changeMap('map');
    fireEvent.contextMenu(await screen.findByText('Altar'));
    await userEvent.click(screen.getByRole('menuitem', { name: 'Delete zone' }));
    await userEvent.click(screen.getByText('Cancel', { selector: 'button' }));
    expect(f.sent).toHaveLength(1);
  });
  it.each(['button', 'menu'] as const)(
    'merges from filtered tick order via %s and clears all ticks only on success',
    async (source) => {
      const gate = deferred<IntentOutcome>();
      const f = await setupZoneList({ respond: () => gate.promise });
      act(() => {
        useZoneTool.setState({ ticked: ['stale', 'crypt', 'altar'] });
      });
      if (source === 'menu') {
        fireEvent.contextMenu(f.container.firstElementChild as HTMLElement);
        await userEvent.click(screen.getByRole('menuitem', { name: 'Merge into “Crypt”' }));
      } else await userEvent.click(screen.getByRole('button', { name: 'Merge into “Crypt”' }));
      expect(f.sent[0]).toMatchObject({
        expected_version: 11,
        intent: { kind: 'merge_zones', into: 'crypt', from: ['altar'] },
      });
      expect(useZoneTool.getState().ticked).toEqual(['stale', 'crypt', 'altar']);
      await act(async () => {
        gate.resolve(accepted);
        await gate.promise;
      });
      await waitFor(() => {
        expect(useZoneTool.getState().ticked).toEqual([]);
      });
    },
  );
  it('retains ticks and shows authoritative merge rejection', async () => {
    const f = await setupZoneList({
      respond: () => ({ status: 'rejected', reason: { code: 'forbidden' } }),
    });
    act(() => {
      useZoneTool.setState({ ticked: ['altar', 'crypt'] });
    });
    await userEvent.click(screen.getByRole('button', { name: 'Merge into “Altar”' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('You are not allowed to do this');
    expect(useZoneTool.getState().ticked).toEqual(['altar', 'crypt']);
    expect(f.sent).toHaveLength(1);
  });
  it('keeps menu merge enabled while the button is pending and captures menu targets at opening', async () => {
    const gate = deferred<IntentOutcome>();
    const f = await setupZoneList({ respond: () => gate.promise });
    act(() => {
      useZoneTool.setState({ ticked: ['altar', 'crypt'] });
    });
    await userEvent.click(screen.getByRole('button', { name: 'Merge into “Altar”' }));
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Merge into “Altar”' })).toBeDisabled();
    });
    fireEvent.contextMenu(f.container.firstElementChild as HTMLElement);
    const menu = screen.getByRole('menuitem', { name: 'Merge into “Altar”' });
    expect(menu).toBeEnabled();
    act(() => {
      useZoneTool.setState({ ticked: ['crypt', 'altar'] });
    });
    await userEvent.click(menu);
    expect(f.sent[1]).toMatchObject({
      expected_version: 7,
      intent: { kind: 'merge_zones', into: 'altar', from: ['crypt'] },
    });
    await act(async () => {
      gate.resolve(accepted);
      await gate.promise;
    });
  });
});
