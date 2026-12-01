import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { deferred, map, MAP_ID, renderWithIpc, setupMapList } from './mapListTestSetup';
import type { RemoteInfo } from '@/shared/ipc/client';
import { MapList } from './MapList';
import { useSelection } from '@/shared/state/selection';
import { useToast } from '@/shared/ui/Toast';
afterEach(() => {
  useSelection.getState().reset();
  useToast.setState({ message: null });
});
const remote: RemoteInfo = {
  server: 'http://localhost',
  session_id: 's',
  session_name: 'C',
  role: 'gm',
  hosted: true,
  status: { state: 'reconnecting', attempt: 1, retry_in_ms: 100 },
};

describe('map list navigation and availability', () => {
  it.each([
    ['gm', false, true, true],
    ['co_gm', false, true, true],
    ['player', false, false, false],
    ['spectator', false, false, false],
    ['gm', true, true, false],
    ['co_gm', true, true, false],
  ] as const)('keeps %s remote=%s toolbar/menu policy', async (role, connected, adds, imports) => {
    const f = await setupMapList({ role, remote: connected ? remote : null });
    expect(screen.queryByRole('button', { name: 'Add map' }) !== null).toBe(adds);
    expect(screen.queryByRole('button', { name: 'Import image…' }) !== null).toBe(imports);
    fireEvent.contextMenu(screen.getByText('Crypt'));
    expect(screen.getAllByRole('menuitem').map((x) => x.textContent)).toEqual(
      adds
        ? [
            'Open',
            'Rename',
            'Show to players',
            'Delete',
            'Add map',
            ...(imports ? ['Import image…'] : []),
          ]
        : ['Open'],
    );
    expect(f.sent).toHaveLength(0);
  });
  it('preserves initial unknown remote as local until its query resolves', async () => {
    const gate = deferred<RemoteInfo | null>();
    const f = renderWithIpc(<MapList />, { remote: gate.promise });
    expect(await screen.findByRole('button', { name: 'Import image…' })).toBeInTheDocument();
    await act(async () => {
      gate.resolve(remote);
      await gate.promise;
    });
    await waitFor(() => {
      expect(screen.queryByRole('button', { name: 'Import image…' })).not.toBeInTheDocument();
    });
    expect(screen.getByRole('button', { name: 'Add map' })).toBeEnabled();
    expect(f.sent).toHaveLength(0);
  });
  it('opens on row/menu, tracks aria-current, and visibility clicks do not open a map', async () => {
    const f = await setupMapList();
    const row = screen.getByText('Crypt').closest('li');
    if (!row) throw Error('missing row');
    await userEvent.click(screen.getByRole('checkbox'));
    expect(useSelection.getState().mapId).toBeNull();
    await userEvent.click(row);
    expect(row).toHaveAttribute('aria-current', 'true');
    expect(useSelection.getState().mapId).toBe(MAP_ID);
    act(() => {
      useSelection.getState().reset();
    });
    fireEvent.contextMenu(screen.getByText('Crypt'), { clientX: 10, clientY: 20 });
    expect(screen.getByRole('menu')).toHaveStyle({ left: '10px', top: '20px' });
    await userEvent.click(screen.getByRole('menuitem', { name: 'Open' }));
    expect(useSelection.getState().mapId).toBe(MAP_ID);
    expect(f.sent).toHaveLength(1);
  });
  it('keeps the current asset icon, empty count and row identity through reorder/version changes', async () => {
    const second = map({ id: 'other', name: 'Other', background_asset_id: null });
    const f = await setupMapList({ maps: [map(), second] });
    const row = screen.getByText('Crypt').closest('li');
    if (!row) throw Error('missing row');
    const imagePath = row.querySelector('.row-icon path')?.getAttribute('d');
    const gridPath = screen
      .getByText('Other')
      .closest('li')
      ?.querySelector('.row-icon path')
      ?.getAttribute('d');
    expect(imagePath).not.toBe(gridPath);
    await userEvent.click(within(row).getByRole('button', { name: 'Delete' }));
    f.replaceMaps([second, map({ version: 20 })]);
    await waitFor(() => {
      expect(row.parentElement?.lastElementChild?.contains(row)).toBe(true);
    });
    expect(within(row).getByRole('button', { name: 'Delete?' })).toHaveFocus();
    fireEvent.keyDown(within(row).getByRole('button', { name: 'Delete?' }), { key: 'Escape' });
    act(() => {
      f.replaceSnapshot({ ...f.snapshot, assets: [] });
    });
    await waitFor(() => {
      expect(row.querySelector('.row-icon path')?.getAttribute('d')).toBe(gridPath);
    });
    f.replaceMaps([]);
    await screen.findByText('No maps yet');
    expect(f.container.querySelector('.nav-count')).toBeNull();
  });
  it('preserves virtual scroll and keyed row DOM on snapshot replacement', async () => {
    const maps = Array.from({ length: 120 }, (_, i) =>
      map({ id: String(i), name: 'Map ' + String(i) }),
    );
    const f = await setupMapList({ maps });
    const list = screen.getByRole('list', { name: 'Maps' }),
      scroll = list.parentElement;
    if (!scroll) throw Error('missing scroll');
    expect(screen.queryByText('Map 119')).not.toBeInTheDocument();
    fireEvent.scroll(scroll, { target: { scrollTop: 3000 } });
    expect(screen.getByText('Map 119')).toBeInTheDocument();
    const row = screen.getByText('Map 119').closest('li');
    f.replaceMaps(maps.map((m) => ({ ...m, name: m.name + ' changed', version: 9 })));
    await waitFor(() => {
      expect(screen.getByText('Map 119 changed').closest('li')).toBe(row);
    });
    expect(scroll.scrollTop).toBe(3000);
  });
});
