import { id, map, mountView, scene } from './mapViewTestSetup';
import { act, createEvent, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { MapView } from './MapView';
import { MapScene } from './MapScene';
import { CHARACTER_DRAG_TYPE } from '@/shared/dragTypes';
import type { CharacterDto, Grid, MapDto, Role } from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';

const character: CharacterDto = {
  id: id(80),
  kind: 'npc',
  name: 'Knight',
  owner: null,
  status: 'active',
  sheet_json: '{}',
  version: 3,
};
function transfer(characterId = character.id, types = [CHARACTER_DRAG_TYPE]) {
  return {
    types,
    getData: vi.fn((type: string) => (type === CHARACTER_DRAG_TYPE ? characterId : '')),
    dropEffect: 'none',
  };
}
function drag(
  view: HTMLElement,
  type: 'dragOver' | 'dragLeave' | 'drop',
  dataTransfer = transfer(),
  point = { x: 100, y: 30 },
  altKey = false,
  relatedTarget: Node | null = null,
) {
  // jsdom has no DragEvent; define its coordinates and relatedTarget explicitly.
  const event = createEvent[type](view, { dataTransfer });
  Object.defineProperties(event, {
    clientX: { value: point.x },
    clientY: { value: point.y },
    altKey: { value: altKey },
    relatedTarget: { value: relatedTarget },
  });
  fireEvent(view, event);
  return event;
}
function setup(role: Role = 'gm', maps: MapDto[] = [map(1, { visible_to_players: true })]) {
  useSelection.setState({ mapId: maps[0]?.id ?? null });
  const f = mountView(<MapView />, maps, role, [], { characters: [character] });
  const view = f.container.querySelector('.map-view');
  if (!(view instanceof HTMLElement)) throw new Error('No map view');
  const ready = async () => {
    await waitFor(() => {
      expect(scene.shown.at(-1)?.map).toBe(maps[0]?.id ?? null);
    });
  };
  return { ...f, view, ready };
}
afterEach(() => {
  vi.restoreAllMocks();
});

describe('character drop on a map', () => {
  it.each(['gm', 'co_gm', 'player', 'spectator'] as const)('guards drop for %s', async (role) => {
    const f = setup(role);
    await f.ready();
    const data = transfer();
    const over = drag(f.view, 'dragOver', data);
    const allowed = role === 'gm' || role === 'co_gm';
    expect(over.defaultPrevented).toBe(allowed);
    expect(data.dropEffect).toBe(allowed ? 'copy' : 'none');
    expect(f.view.dataset.dropping).toBe(String(allowed));
    const drop = drag(f.view, 'drop', data);
    expect(drop.defaultPrevented).toBe(allowed);
    if (allowed) {
      await waitFor(() => {
        expect(f.sent).toHaveLength(1);
      });
      expect(f.sent[0]?.expected_version).toBeNull();
      expect(f.sent[0]?.intent).toEqual({
        kind: 'create_token',
        id: expect.any(String) as unknown,
        map_id: id(1),
        character_id: character.id,
        asset_id: null,
        name: 'Knight',
        x: 1680,
        y: 560,
        rotation: 0,
        scale: 1,
        layer: 'tokens',
        visible: true,
        disposition: 'neutral',
      });
    } else {
      expect(f.sent).toHaveLength(0);
      expect(data.getData).not.toHaveBeenCalled();
    }
    expect(f.view.dataset.dropping).toBe('false');
  });
  it.each(['no-map', 'not-ready', 'renderer-failed'])('refuses drop when %s', async (state) => {
    scene.deferredReady = state === 'not-ready';
    if (state === 'renderer-failed') scene.rendererError = new Error('No renderer');
    const f = setup('gm', state === 'no-map' ? [] : [map(1)]);
    if (state === 'no-map') await f.ready();
    else await screen.findByRole('toolbar', { name: 'Fog' });
    const data = transfer();
    expect(drag(f.view, 'dragOver', data).defaultPrevented).toBe(false);
    expect(drag(f.view, 'drop', data).defaultPrevented).toBe(false);
    expect(data.getData).not.toHaveBeenCalled();
    expect(f.sent).toHaveLength(0);
  });
  it('refuses an unrelated MIME without reading data and clears the previous hint', async () => {
    const f = setup();
    await f.ready();
    drag(f.view, 'dragOver');
    expect(screen.getByText('Drop to place the token')).toBeInTheDocument();
    const data = transfer(character.id, ['text/plain']);
    expect(drag(f.view, 'drop', data).defaultPrevented).toBe(false);
    expect(data.getData).not.toHaveBeenCalled();
    expect(screen.queryByText('Drop to place the token')).not.toBeInTheDocument();
    expect(f.sent).toHaveLength(0);
  });
  it('refuses a character missing from the snapshot', async () => {
    const f = setup();
    await f.ready();
    const data = transfer(id(81));
    expect(drag(f.view, 'drop', data).defaultPrevented).toBe(true);
    expect(data.getData).toHaveBeenCalledExactlyOnceWith(CHARACTER_DRAG_TYPE);
    expect(f.sent).toHaveLength(0);
  });
  it('keeps the hint for child transitions and removes it on an outside leave', async () => {
    const f = setup();
    await f.ready();
    drag(f.view, 'dragOver');
    const child = screen.getByRole('toolbar', { name: 'Fog' });
    drag(f.view, 'dragLeave', transfer(), undefined, false, child);
    expect(f.view.dataset.dropping).toBe('true');
    drag(f.view, 'dragLeave');
    expect(f.view.dataset.dropping).toBe('false');
    expect(f.sent).toHaveLength(0);
  });
  it.each([false, true])('converts root offsets through the scene with Alt=%s', async (alt) => {
    const conversion = vi
      .spyOn(MapScene.prototype, 'canvasToMap')
      .mockImplementation((x, y) => ({ x: (x - 10) / 2, y: (y + 20) / 2 }));
    const f = setup();
    await f.ready();
    vi.spyOn(f.view, 'getBoundingClientRect').mockReturnValue(new DOMRect(50, 20, 1000, 800));
    drag(f.view, 'drop', transfer(), { x: 180, y: 40 }, alt);
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(conversion).toHaveBeenCalledWith(130, 20);
    expect(f.sent[0]?.intent).toMatchObject(alt ? { x: 960, y: 320 } : { x: 560, y: 560 });
  });
  const grids: [Grid['kind'], number, number][] = [
    ['square', 0, 480],
    ['hex_flat', 160, 160],
    ['hex_pointy', 160, 160],
    ['none', 160, 160],
  ];
  it.each(grids)('keeps %s snapping, offsets and clamp', async (kind, x, y) => {
    const f = setup('gm', [map(1, { grid: { kind, cell_size: 70, offset_x: 20, offset_y: -5 } })]);
    await f.ready();
    drag(f.view, 'drop', transfer(), { x: 10, y: 10 });
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]?.intent).toMatchObject({ x, y });
  });
  it.each([
    { x: -1, y: 0 },
    { x: 0, y: -1 },
    { x: 4001, y: 0 },
    { x: 0, y: 3001 },
    { x: NaN, y: 20 },
    { x: 20, y: Infinity },
    { x: -Infinity, y: 20 },
  ])('rejects outside/non-finite map point %j before snap or clamp', async (point) => {
    vi.spyOn(MapScene.prototype, 'canvasToMap').mockReturnValue(point);
    const f = setup();
    await f.ready();
    drag(f.view, 'drop');
    expect(f.sent).toHaveLength(0);
  });
  it.each([
    { x: 0, y: 0 },
    { x: 4000, y: 3000 },
  ])('accepts the exact map boundary %j', async (point) => {
    const f = setup();
    await f.ready();
    drag(f.view, 'drop', transfer(), point, true);
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]?.intent).toMatchObject({ x: point.x * 16, y: point.y * 16 });
  });
  it('uses the current map and character name, keeping the hint until drop', async () => {
    const f = setup('gm', [
      map(1),
      map(2, {
        width: 100,
        height: 80,
        grid: { kind: 'none', cell_size: 70, offset_x: 0, offset_y: 0 },
      }),
    ]);
    await f.ready();
    drag(f.view, 'dragOver');
    act(() => {
      f.replaceSnapshot({
        ...f.snapshot(),
        characters: [{ ...character, name: 'Latest name', version: 4 }],
      });
      useSelection.setState({ mapId: id(2) });
    });
    await waitFor(() => {
      expect(scene.shown.at(-1)?.map).toBe(id(2));
    });
    expect(f.view.dataset.dropping).toBe('true');
    drag(f.view, 'drop', transfer(), { x: 90, y: 70 });
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]?.intent).toMatchObject({
      map_id: id(2),
      name: 'Latest name',
      x: 1440,
      y: 1120,
    });
  });
  it('refuses a character removed after dragOver', async () => {
    const tokens = vi.spyOn(MapScene.prototype, 'setTokens');
    const f = setup();
    await f.ready();
    drag(f.view, 'dragOver');
    const shown = tokens.mock.calls.length;
    act(() => {
      f.replaceSnapshot({ ...f.snapshot(), characters: [] });
    });
    await waitFor(() => {
      expect(tokens.mock.calls.length).toBeGreaterThan(shown);
    });
    drag(f.view, 'drop');
    expect(f.sent).toHaveLength(0);
  });
  it('sends one fresh token per drop while the previous command is pending', async () => {
    const f = setup();
    await f.ready();
    const complete: ((value: unknown) => void)[] = [];
    f.respondWith(
      () =>
        new Promise((resolve) => {
          complete.push(resolve);
        }),
    );
    drag(f.view, 'drop');
    drag(f.view, 'drop');
    await waitFor(() => {
      expect(f.sent).toHaveLength(2);
    });
    const ids = f.sent.map((e) => ('id' in e.intent ? e.intent.id : null));
    expect(ids[0]).not.toBe(ids[1]);
    act(() => {
      complete.forEach((resolve) => {
        resolve({ status: 'accepted', seq: 2 });
      });
    });
  });
});
