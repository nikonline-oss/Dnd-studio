import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { accepted, altar, crypt, deferred, setupZoneList } from './zoneListTestSetup';
import { useZoneTool } from './zoneTool';
import type { IntentOutcome } from '@/shared/ipc/client';

describe('zone row color and occlusion', () => {
  it('preserves missing/default, zero and stored hex color values', async () => {
    await setupZoneList({ zones: [altar, { ...crypt, color: 0 }] });
    expect(screen.getByLabelText('Color of zone Altar')).toHaveValue('#9b7bff');
    expect(screen.getByLabelText('Color of zone Crypt')).toHaveValue('#000000');
  });
  it('submits the current row version and exact parsed color without changing geometry', async () => {
    const f = await setupZoneList();
    f.replaceZones([{ ...altar, color: 0x000001, version: 22 }, crypt]);
    await waitFor(() => {
      expect(screen.getByLabelText('Color of zone Altar')).toHaveValue('#000001');
    });
    fireEvent.change(screen.getByLabelText('Color of zone Altar'), {
      target: { value: '#abcdef' },
    });
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]).toMatchObject({
      expected_version: 22,
      intent: { kind: 'set_zone_color', id: 'altar', color: 0xabcdef },
    });
    expect(f.sent[0]?.intent).not.toHaveProperty('shape');
  });
  it.each(['sight', 'effect'] as const)(
    'defaults missing occlusion to false and changes only %s',
    async (channel) => {
      const f = await setupZoneList();
      const name = channel === 'sight' ? 'Block sight: Altar' : 'Block effect: Altar';
      expect(screen.getByRole('checkbox', { name })).not.toBeChecked();
      await userEvent.click(screen.getByRole('checkbox', { name }));
      expect(f.sent[0]).toMatchObject({
        expected_version: 7,
        intent: {
          kind: 'set_zone_occlusion',
          id: 'altar',
          occlusion: { sight: channel === 'sight', effect: channel === 'effect' },
        },
      });
    },
  );
  it('preserves the independent effect blocker when sight is changed', async () => {
    const f = await setupZoneList();
    expect(screen.getByRole('checkbox', { name: 'Block effect: Crypt' })).toBeChecked();
    await userEvent.click(screen.getByRole('checkbox', { name: 'Block sight: Crypt' }));
    expect(f.sent[0]).toMatchObject({
      expected_version: 11,
      intent: { kind: 'set_zone_occlusion', id: 'crypt', occlusion: { sight: true, effect: true } },
    });
  });
  it.each([true, false])(
    'color menu reads the live ref after removing its original row, restored=%s',
    async (restore) => {
      const f = await setupZoneList();
      const oldInput = screen.getByLabelText('Color of zone Altar');
      const oldClick = vi.spyOn(oldInput, 'click');
      fireEvent.contextMenu(screen.getByText('Altar'));
      const item = screen.getByRole('menuitem', { name: 'Color of zone Altar' });
      f.changeMap('empty');
      let currentClick;
      if (restore) {
        f.changeMap('map');
        const input = screen.getByLabelText('Color of zone Altar');
        expect(input).not.toBe(oldInput);
        currentClick = vi.spyOn(input, 'click');
      }
      await userEvent.click(item);
      expect(oldClick).not.toHaveBeenCalled();
      if (currentClick) expect(currentClick).toHaveBeenCalledOnce();
      expect(f.sent).toHaveLength(0);
    },
  );
  it('keeps the existing pending differences for fields, ticks, inline rename and row actions', async () => {
    const gate = deferred<IntentOutcome>();
    const f = await setupZoneList({ respond: () => gate.promise });
    fireEvent.change(screen.getByLabelText('Color of zone Altar'), {
      target: { value: '#abcdef' },
    });
    await waitFor(() => {
      expect(screen.getByLabelText('Color of zone Altar')).toBeDisabled();
    });
    expect(screen.getByRole('checkbox', { name: 'Block sight: Altar' })).toBeDisabled();
    expect(screen.getByRole('checkbox', { name: 'Block effect: Altar' })).toBeDisabled();
    expect(screen.getByRole('checkbox', { name: 'Tick Altar' })).toBeEnabled();
    expect(screen.getByRole('button', { name: 'Edit “Altar” on the map' })).toBeEnabled();
    const row = screen.getByText('Altar').closest('li');
    if (!row) throw Error('missing row');
    expect(within(row).getByRole('button', { name: 'Delete zone' })).toBeEnabled();
    fireEvent.doubleClick(screen.getByText('Altar'));
    expect(screen.getByRole('textbox', { name: 'Rename zone' })).toBeEnabled();
    fireEvent.keyDown(screen.getByRole('textbox', { name: 'Rename zone' }), { key: 'Escape' });
    act(() => {
      useZoneTool.setState({ ticked: ['altar', 'crypt'] });
    });
    expect(screen.getByRole('button', { name: 'Merge into “Altar”' })).toBeDisabled();
    expect(f.sent).toHaveLength(1);
    await act(async () => {
      gate.resolve(accepted);
      await gate.promise;
    });
  });
});
