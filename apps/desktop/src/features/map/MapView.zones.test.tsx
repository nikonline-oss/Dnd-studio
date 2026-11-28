import { id, map, mountView, scene } from './mapViewTestSetup';
import { act, fireEvent, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import { MapView } from './MapView';
import { ZoneList } from './ZoneList';
import { useZoneTool } from './zoneTool';
import { useSelection } from '@/shared/state/selection';
import type { Role, ZoneDto, ZoneShape } from '@/shared/ipc/client';

const shape: ZoneShape = { type: 'rect', x: 160, y: 320, width: 480, height: 640 };
const zone: ZoneDto = { id: id(90), map_id: id(1), name: 'Altar', shape, version: 7 };
function setup(role: Role = 'gm', zones = [zone]) {
  useSelection.setState({ mapId: id(1) });
  const f = mountView(
    <>
      <MapView />
      <ZoneList mapId={id(1)} />
    </>,
    [map(1, { visible_to_players: true }), map(2, { visible_to_players: true })],
    role,
    [],
    { zones },
  );
  const ready = async () => {
    await waitFor(() => {
      expect(scene.shown.at(-1)?.map).toBe(id(1));
    });
  };
  const rename = async () => {
    await ready();
    act(() => {
      scene.zoneEdit?.onRename(zone.id);
    });
    return screen.findByRole('textbox', { name: 'Zone name' });
  };
  const updateZones = (next: ZoneDto[]) => {
    act(() => {
      f.replaceSnapshot({ ...f.snapshot(), zones: next });
    });
  };
  return { ...f, ready, rename, updateZones };
}
beforeEach(() => {
  useZoneTool.setState({
    drawing: { mode: 'new' },
    creating: false,
    editing: false,
    selected: null,
    ticked: [],
  });
});

describe('map tools and zone commands', () => {
  it.each(['gm', 'co_gm', 'player'] as const)('keeps zone tools private for %s', async (role) => {
    const f = setup(role);
    await f.ready();
    if (role === 'player') {
      expect(screen.queryByRole('toolbar', { name: 'Fog' })).not.toBeInTheDocument();
      expect(scene.tools.every((tool) => tool === null)).toBe(true);
      expect(scene.zones.at(-1)).toEqual([]);
    } else expect(await screen.findByRole('radio', { name: 'Edit zones' })).toBeInTheDocument();
  });
  it('restores the chosen fog tool after zone editing, replace/add and new drawing', async () => {
    const f = setup();
    await f.ready();
    await userEvent.click(await screen.findByRole('radio', { name: 'Brush' }));
    act(() => {
      useZoneTool.getState().setEditing(true);
    });
    expect(scene.editing.at(-1)).toBe(true);
    expect(scene.tools.at(-1)).toBeNull();
    act(() => {
      useZoneTool.getState().draw({ mode: 'replace', zoneId: zone.id });
    });
    expect(scene.tools.at(-1)?.shape).toBe('zone');
    act(() => {
      useZoneTool.getState().draw({ mode: 'new' });
    });
    expect(scene.tools.at(-1)?.shape).toBe('brush');
    act(() => {
      useZoneTool.getState().draw({ mode: 'add', zoneId: zone.id });
    });
    expect(scene.tools.at(-1)?.shape).toBe('zone');
    act(() => {
      useZoneTool.getState().draw({ mode: 'new' });
      useZoneTool.getState().create();
    });
    expect(scene.tools.at(-1)?.shape).toBe('zone');
    act(() => {
      useZoneTool.getState().draw({ mode: 'new' });
    });
    expect(scene.tools.at(-1)?.shape).toBe('brush');
  });
  it.each([
    ['  Shrine  ', 'Shrine'],
    ['   ', null],
    ['Altar', null],
  ])('trims or skips map rename %s', async (name, expected) => {
    const f = setup();
    const field = await f.rename();
    fireEvent.change(field, { target: { value: name } });
    fireEvent.blur(field);
    await waitFor(() => {
      expect(screen.queryByRole('textbox', { name: 'Zone name' })).not.toBeInTheDocument();
    });
    if (expected === null) expect(f.sent).toHaveLength(0);
    else {
      await waitFor(() => {
        expect(f.sent).toHaveLength(1);
      });
      expect(f.sent[0]?.expected_version).toBe(7);
      expect(f.sent[0]?.intent).toEqual({
        kind: 'update_zone',
        id: zone.id,
        name: expected,
        shape: null,
      });
    }
  });
  it.each(['Enter', 'Escape'])(
    'handles %s through blur without a duplicate rename',
    async (key) => {
      const f = setup();
      const field = await f.rename();
      await userEvent.clear(field);
      await userEvent.type(field, 'Changed');
      await userEvent.keyboard(`{${key}}`);
      expect(screen.queryByRole('textbox', { name: 'Zone name' })).not.toBeInTheDocument();
      if (key === 'Escape') expect(f.sent).toHaveLength(0);
      else
        await waitFor(() => {
          expect(f.sent).toHaveLength(1);
        });
    },
  );
  it('keeps the draft input and reads the latest zone version when committing', async () => {
    const f = setup();
    const field = await f.rename();
    fireEvent.change(field, { target: { value: 'Draft' } });
    f.updateZones([{ ...zone, name: 'Server name', version: 9 }]);
    await waitFor(() => {
      expect(scene.zones.at(-1)?.[0]?.version).toBe(9);
    });
    expect(screen.getByRole('textbox', { name: 'Zone name' })).toBe(field);
    expect(field).toHaveValue('Draft');
    fireEvent.blur(field);
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]).toMatchObject({
      expected_version: 9,
      intent: { kind: 'update_zone', name: 'Draft' },
    });
  });
  it('resets selection and rename when the shown map changes', async () => {
    const f = setup();
    await f.rename();
    act(() => {
      scene.zoneEdit?.onSelect(zone.id);
      useSelection.setState({ mapId: id(2) });
    });
    await waitFor(() => {
      expect(scene.shown.at(-1)?.map).toBe(id(2));
    });
    expect(screen.queryByRole('textbox', { name: 'Zone name' })).not.toBeInTheDocument();
    expect(useZoneTool.getState().selected).toBeNull();
    expect(f.sent).toHaveLength(0);
  });
  it('hides rename when its zone disappears from the snapshot', async () => {
    const f = setup();
    await f.rename();
    f.updateZones([]);
    await waitFor(() => {
      expect(screen.queryByRole('textbox', { name: 'Zone name' })).not.toBeInTheDocument();
    });
    expect(f.sent).toHaveLength(0);
  });
  for (const edit of [{ shape }, { label: { x: 800, y: 960 } }, {}]) {
    it(`preserves original version and explicit nullable edit fields ${JSON.stringify(edit)}`, async () => {
      const f = setup();
      await f.ready();
      f.updateZones([{ ...zone, version: 9 }]);
      await waitFor(() => {
        expect(scene.zones.at(-1)?.[0]?.version).toBe(9);
      });
      act(() => {
        scene.zoneEdit?.onEdit(zone, edit);
      });
      await waitFor(() => {
        expect(f.sent).toHaveLength(1);
      });
      expect(f.sent[0]?.expected_version).toBe(7);
      expect(f.sent[0]?.intent).toEqual({
        kind: 'update_zone',
        id: zone.id,
        name: null,
        shape: 'shape' in edit ? edit.shape : null,
        label: 'label' in edit ? edit.label : null,
      });
    });
  }
  it('names a new zone from the latest shown-map count', async () => {
    const f = setup();
    await f.ready();
    f.updateZones([zone, { ...zone, id: id(91) }, { ...zone, id: id(92), map_id: id(2) }]);
    await waitFor(() => {
      expect(scene.zones.at(-1)).toHaveLength(2);
    });
    act(() => {
      scene.onZone?.(shape);
    });
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]?.intent).toMatchObject({
      kind: 'create_zone',
      map_id: id(1),
      name: 'Zone 3',
      shape,
    });
    expect(f.sent[0]?.expected_version).toBeNull();
  });
  it.each(['replace', 'add'] as const)(
    'keeps %s shape semantics and resets drawing mode before acceptance',
    async (mode) => {
      const nested: ZoneShape = {
        type: 'union',
        parts: [shape, { type: 'union', parts: [shape] }],
      };
      const f = setup('gm', [{ ...zone, shape: nested }]);
      await f.ready();
      let finish: (value: unknown) => void = () => {};
      f.respondWith(
        () =>
          new Promise((resolve) => {
            finish = resolve;
          }),
      );
      act(() => {
        useZoneTool.getState().draw({ mode, zoneId: zone.id });
      });
      act(() => {
        scene.onZone?.(shape);
      });
      expect(useZoneTool.getState().drawing).toEqual({ mode: 'new' });
      await waitFor(() => {
        expect(f.sent).toHaveLength(1);
      });
      expect(f.sent[0]?.intent).toEqual({
        kind: 'update_zone',
        id: zone.id,
        name: null,
        shape: mode === 'replace' ? shape : { type: 'union', parts: [shape, shape, shape] },
      });
      expect(f.sent[0]?.expected_version).toBe(7);
      act(() => {
        finish({ status: 'accepted', seq: 2 });
      });
    },
  );
  it('rolls back the current scene override after edit rejection', async () => {
    const f = setup();
    await f.ready();
    f.respondWith(() => ({ status: 'rejected', reason: { code: 'forbidden' } }));
    act(() => {
      scene.zoneEdit?.onEdit(zone, { label: { x: 800, y: 960 } });
    });
    await waitFor(() => {
      expect(scene.clearZoneOverride).toHaveBeenCalledOnce();
    });
    expect(f.sent).toHaveLength(1);
  });
  it.each(['inline', 'context'])(
    'keeps ZoneList %s rename version and omitted label',
    async (path) => {
      const f = setup();
      await f.ready();
      const name = await screen.findByText('Altar');
      if (path === 'inline') fireEvent.doubleClick(name);
      else {
        fireEvent.contextMenu(name);
        await userEvent.click(screen.getByRole('menuitem', { name: 'Rename zone' }));
      }
      const field = screen.getByRole('textbox', { name: 'Rename zone' });
      await userEvent.clear(field);
      await userEvent.type(field, 'Shrine');
      if (path === 'inline') await userEvent.keyboard('{Enter}');
      else await userEvent.click(screen.getByRole('button', { name: 'Save' }));
      await waitFor(() => {
        expect(f.sent).toHaveLength(1);
      });
      expect(f.sent[0]?.expected_version).toBe(7);
      expect(f.sent[0]?.intent).toEqual({
        kind: 'update_zone',
        id: zone.id,
        name: 'Shrine',
        shape: null,
      });
    },
  );
});
