import { act, fireEvent, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { altar, crypt, setupZoneList, zone } from './zoneListTestSetup';
import { useZoneTool } from './zoneTool';

describe('zone list scope and tool transitions', () => {
  it.each(['gm', 'co_gm', 'player', 'spectator'] as const)(
    'keeps zone management private for %s',
    async (role) => {
      const f = await setupZoneList({ role });
      if (role === 'gm' || role === 'co_gm')
        expect(screen.getByRole('list', { name: 'Zones' })).toBeInTheDocument();
      else expect(f.container).toBeEmptyDOMElement();
      expect(f.sent).toHaveLength(0);
    },
  );
  it('filters by mapId, shows empty hint and preserves filtered tick order without resetting the store', async () => {
    const other = zone('other', 'Other', { map_id: 'elsewhere' });
    const f = await setupZoneList({ zones: [altar, crypt, other] });
    act(() => {
      useZoneTool.setState({ ticked: ['missing', 'other', 'crypt', 'altar'] });
    });
    expect(screen.queryByText('Other')).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Merge into “Crypt”' })).toBeEnabled();
    f.changeMap('elsewhere');
    expect(screen.getByText('Other')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Merge into “Other”' })).toBeDisabled();
    expect(useZoneTool.getState().ticked).toEqual(['missing', 'other', 'crypt', 'altar']);
    f.changeMap('empty');
    expect(
      screen.getByText('No zones. Draw one with the map tool — only GMs see zones.'),
    ).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /Merge into/ })).not.toBeInTheDocument();
    expect(useZoneTool.getState().ticked).toHaveLength(4);
  });
  it.each(['row', 'menu'])(
    'edits using the %s action: setEditing before select, preserving ticks',
    async (source) => {
      const f = await setupZoneList();
      act(() => {
        useZoneTool.setState({
          drawing: { mode: 'add', zoneId: 'crypt' },
          creating: true,
          ticked: ['crypt'],
        });
      });
      if (source === 'menu') {
        fireEvent.contextMenu(screen.getByText('Altar'));
        await userEvent.click(screen.getByRole('menuitem', { name: 'Edit “Altar” on the map' }));
      } else await userEvent.click(screen.getByRole('button', { name: 'Edit “Altar” on the map' }));
      expect(useZoneTool.getState()).toMatchObject({
        drawing: { mode: 'new' },
        editing: true,
        creating: false,
        selected: 'altar',
        ticked: ['crypt'],
      });
      expect(screen.getByText('Altar').closest('li')).toHaveAttribute('aria-current', 'true');
      expect(screen.getByText('Crypt').closest('li')).not.toHaveAttribute('aria-current');
      expect(f.sent).toHaveLength(0);
    },
  );
  it.each([
    ['row', 'replace'],
    ['menu', 'replace'],
    ['row', 'add'],
    ['menu', 'add'],
  ] as const)('draws %s/%s and cancels using the old store transition', async (source, mode) => {
    const f = await setupZoneList();
    act(() => {
      useZoneTool.setState({ editing: true, selected: 'crypt', ticked: ['altar'] });
    });
    const name = mode === 'replace' ? 'Redraw' : 'Add a part';
    if (source === 'menu') {
      fireEvent.contextMenu(screen.getByText('Altar'));
      await userEvent.click(screen.getByRole('menuitem', { name }));
    } else await userEvent.click(screen.getAllByRole('button', { name })[0] as HTMLElement);
    expect(useZoneTool.getState()).toMatchObject({
      drawing: { mode, zoneId: 'altar' },
      editing: false,
      creating: false,
      selected: 'crypt',
    });
    expect(screen.getByRole('status')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(useZoneTool.getState()).toMatchObject({
      drawing: { mode: 'new' },
      editing: false,
      selected: 'crypt',
      ticked: ['altar'],
    });
    expect(screen.queryByRole('status')).not.toBeInTheDocument();
    expect(f.sent).toHaveLength(0);
  });
  it('creates from the background menu and keeps the existing selected zone and ticked ids', async () => {
    const f = await setupZoneList();
    act(() => {
      useZoneTool.setState({ editing: true, selected: 'crypt', ticked: ['altar'] });
    });
    fireEvent.contextMenu(f.container.firstElementChild as HTMLElement);
    expect(screen.getAllByRole('menuitem').map((el) => el.textContent)).toEqual([
      'Draw a zone',
      'Merge into “Altar”',
    ]);
    await userEvent.click(screen.getByRole('menuitem', { name: 'Draw a zone' }));
    expect(useZoneTool.getState()).toMatchObject({
      creating: true,
      editing: false,
      drawing: { mode: 'new' },
      selected: 'crypt',
      ticked: ['altar'],
    });
    expect(f.sent).toHaveLength(0);
  });
  it('keeps row-menu ordering and toggles a tick without game intents', async () => {
    const f = await setupZoneList();
    fireEvent.contextMenu(screen.getByText('Altar'), { clientX: 20, clientY: 30 });
    expect(screen.getAllByRole('menuitem').map((el) => el.textContent)).toEqual([
      'Edit “Altar” on the map',
      'Rename zone',
      'Color of zone Altar',
      'Redraw',
      'Add a part',
      'Tick Altar',
      'Delete zone',
      'Draw a zone',
      'Merge into “”',
    ]);
    expect(screen.getByRole('menu')).toHaveStyle({ left: '20px', top: '30px' });
    await userEvent.click(screen.getByRole('menuitem', { name: 'Tick Altar' }));
    expect(screen.getByRole('checkbox', { name: 'Tick Altar' })).toBeChecked();
    await userEvent.click(screen.getByRole('checkbox', { name: 'Tick Altar' }));
    expect(useZoneTool.getState().ticked).toEqual([]);
    expect(f.sent).toHaveLength(0);
  });
});
