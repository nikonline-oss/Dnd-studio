import { act, fireEvent, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { accepted, deferred, map, MAP_ID, setupMapList } from './mapListTestSetup';
import type { IntentOutcome } from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';
import { useToast } from '@/shared/ui/Toast';
import * as ids from '@/shared/ipc/uuid';
afterEach(() => {
  useSelection.getState().reset();
  useToast.setState({ message: null });
  vi.restoreAllMocks();
});
async function context(label: string) {
  fireEvent.contextMenu(screen.getByText('Crypt'));
  await userEvent.click(screen.getByRole('menuitem', { name: label }));
}

describe('map list common commands', () => {
  it.each(['toolbar', 'menu'] as const)(
    'creates from %s with current count/default packet and lazy ids, opens only after success',
    async (source) => {
      const gate = deferred<IntentOutcome>(),
        uuid = vi.spyOn(ids, 'uuidv7');
      const f = await setupMapList({ maps: [], submitResponse: () => gate.promise });
      expect(uuid).not.toHaveBeenCalled();
      f.replaceMaps([map(), map({ id: 'other', name: 'Other' })]);
      await screen.findByText('Crypt');
      if (source === 'menu') {
        fireEvent.contextMenu(screen.getByRole('list', { name: 'Maps' }));
        await userEvent.click(screen.getByRole('menuitem', { name: 'Add map' }));
      } else await userEvent.click(screen.getByRole('button', { name: 'Add map' }));
      expect(uuid).toHaveBeenCalledTimes(2);
      expect(f.sent[0]).toMatchObject({
        expected_version: null,
        intent: {
          kind: 'create_map',
          name: 'New map 3',
          background_asset_id: null,
          width: 4000,
          height: 3000,
          grid: { kind: 'square', cell_size: 70, offset_x: 0, offset_y: 0 },
          visible_to_players: false,
        },
      });
      expect(useSelection.getState().mapId).toBeNull();
      const intent = f.sent[0]?.intent;
      if (intent?.kind !== 'create_map') throw Error('missing create');
      await act(async () => {
        gate.resolve(accepted);
        await gate.promise;
      });
      await waitFor(() => {
        expect(useSelection.getState().mapId).toBe(intent.id);
      });
    },
  );
  it('does not open a rejected created map', async () => {
    const f = await setupMapList({
      outcome: { status: 'rejected', reason: { code: 'forbidden' } },
    });
    await userEvent.click(screen.getByRole('button', { name: 'Add map' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('You are not allowed');
    expect(useSelection.getState().mapId).toBeNull();
    expect(f.sent).toHaveLength(1);
  });
  it.each(['inline', 'context'] as const)(
    'retains the %s rename version after fresh props and trims in the same caller',
    async (source) => {
      const f = await setupMapList();
      if (source === 'context') await context('Rename');
      else fireEvent.doubleClick(screen.getByText('Crypt'));
      const input = screen.getByRole('textbox', { name: 'Rename' });
      fireEvent.change(input, { target: { value: '  Draft  ' } });
      f.replaceMaps([map({ name: 'Server', version: 22 })]);
      await waitFor(() => {
        expect(
          f.client.getQueryData<{ maps: { version: number }[] }>(['snapshot'])?.maps[0]?.version,
        ).toBe(22);
      });
      expect(screen.getByRole('textbox', { name: 'Rename' })).toBe(input);
      if (source === 'context') await userEvent.click(screen.getByRole('button', { name: 'Save' }));
      else await userEvent.keyboard('{Enter}');
      expect(f.sent[0]).toMatchObject({
        expected_version: source === 'context' ? 3 : 22,
        intent: {
          kind: 'update_map',
          id: MAP_ID,
          name: 'Draft',
          description: null,
          grid: null,
          visible_to_players: null,
        },
      });
    },
  );
  it('keeps captured visibility intent while checkbox uses current boolean/version', async () => {
    const f = await setupMapList();
    fireEvent.contextMenu(screen.getByText('Crypt'));
    const show = screen.getByRole('menuitem', { name: 'Show to players' });
    f.replaceMaps([map({ visible_to_players: true, version: 22 })]);
    await waitFor(() => {
      expect(screen.getByRole('checkbox')).toBeChecked();
    });
    await userEvent.click(show);
    expect(f.sent[0]).toMatchObject({
      expected_version: 3,
      intent: { visible_to_players: true, name: null, description: null, grid: null },
    });
    await userEvent.click(screen.getByRole('checkbox'));
    expect(f.sent[1]).toMatchObject({
      expected_version: 22,
      intent: { visible_to_players: false, name: null, description: null, grid: null },
    });
  });
  it.each(['row', 'context'] as const)(
    'deletes through %s confirmation, keeping captured/fresh version policy',
    async (source) => {
      const f = await setupMapList();
      if (source === 'context') await context('Delete');
      else await userEvent.click(screen.getByRole('button', { name: 'Delete' }));
      expect(f.sent).toHaveLength(0);
      f.replaceMaps([map({ version: 22, name: 'Server' })]);
      if (source === 'row')
        await waitFor(() => {
          expect(screen.getByText('Server')).toBeInTheDocument();
        });
      await userEvent.click(screen.getByRole('button', { name: 'Delete?' }));
      expect(f.sent[0]).toMatchObject({
        expected_version: source === 'context' ? 3 : 22,
        intent: { kind: 'delete_map', id: MAP_ID },
      });
    },
  );
  it('retains menu/row actions while submit is pending and only disables add toolbar', async () => {
    const gate = deferred<IntentOutcome>();
    const f = await setupMapList({ submitResponse: () => gate.promise });
    await userEvent.click(screen.getByRole('button', { name: 'Add map' }));
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Add map' })).toBeDisabled();
    });
    expect(screen.getByRole('button', { name: 'Import image…' })).toBeEnabled();
    expect(screen.getByRole('checkbox')).toBeEnabled();
    expect(screen.getByRole('button', { name: 'Delete' })).toBeEnabled();
    fireEvent.contextMenu(screen.getByText('Crypt'));
    for (const item of screen.getAllByRole('menuitem')) expect(item).toBeEnabled();
    await userEvent.click(screen.getByRole('menuitem', { name: 'Show to players' }));
    expect(f.sent).toHaveLength(2);
    await act(async () => {
      gate.resolve(accepted);
      await gate.promise;
    });
  });
  it('preserves empty/unchanged inline rename no-op and context cancellation', async () => {
    const f = await setupMapList();
    for (const name of ['  ', 'Crypt']) {
      fireEvent.doubleClick(screen.getByText('Crypt'));
      const input = screen.getByRole('textbox', { name: 'Rename' });
      fireEvent.change(input, { target: { value: name } });
      fireEvent.keyDown(input, { key: 'Enter' });
    }
    expect(f.sent).toHaveLength(0);
    await context('Delete');
    await userEvent.click(screen.getByText('Cancel', { selector: 'button' }));
    expect(f.sent).toHaveLength(0);
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });
});
