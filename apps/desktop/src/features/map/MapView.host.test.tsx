import { id, map, mountView, scene } from './mapViewTestSetup';
import { hero, source } from './mapActionTestSetup';
import { act, screen, waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { MapView } from './MapView';
import { useSelection } from '@/shared/state/selection';
import { useZoneTool } from './zoneTool';
import type { FogShape, ZoneDto } from '@/shared/ipc/client';

const shape: FogShape = { type: 'rect', x: 160, y: 160, width: 320, height: 320 };
const zone: ZoneDto = {
  id: id(90),
  map_id: id(1),
  name: 'Zone',
  shape,
  label: null,
  color: 0x123456,
  version: 7,
};
function setup(strict = false) {
  useSelection.setState({ mapId: id(1), tokenId: null, inspect: 'map' });
  return mountView(
    <MapView />,
    [map(1), map(2)],
    'gm',
    [],
    { tokens: [source], characters: [hero], zones: [zone] },
    { strictMode: strict },
  );
}
async function ready() {
  await waitFor(() => {
    expect(scene.tokens.some((v) => v.token.id === source.id)).toBe(true);
  });
}

describe('MapView host lifecycle and current callbacks', () => {
  it('creates one scene across snapshot/map renders and destroys it on unmount', async () => {
    const f = setup();
    await ready();
    act(() => {
      f.replaceSnapshot({ ...f.snapshot(), seq: 2 });
      useSelection.setState({ mapId: id(2) });
    });
    await waitFor(() => {
      expect(scene.shown.at(-1)?.map).toBe(id(2));
    });
    expect(scene.constructed).toHaveBeenCalledOnce();
    f.unmount();
    expect(scene.destroy).toHaveBeenCalledOnce();
  });
  it('releases each scene in a StrictMode mount/cleanup cycle', async () => {
    const f = setup(true);
    await ready();
    expect(scene.constructed).toHaveBeenCalledTimes(2);
    expect(scene.destroy).toHaveBeenCalledOnce();
    f.unmount();
    expect(scene.destroy).toHaveBeenCalledTimes(2);
  });
  it('uses committed callbacks from the current map when renderer ready is delayed', async () => {
    scene.deferredReady = true;
    const f = setup();
    await screen.findByText('Map 1');
    expect(scene.constructed).not.toHaveBeenCalled();
    act(() => {
      useSelection.setState({ mapId: id(2) });
    });
    await screen.findByText('Map 2');
    act(() => {
      scene.ready?.();
    });
    await waitFor(() => {
      expect(scene.shown.at(-1)?.map).toBe(id(2));
    });
    act(() => {
      scene.onFog?.('hide', [shape]);
    });
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]?.intent).toMatchObject({ kind: 'apply_fog', map_id: id(2) });
    expect(scene.constructed).toHaveBeenCalledOnce();
  });
  it('keeps initial callbacks as noops until the passive effects commit', async () => {
    scene.onConstruct = () => {
      scene.onFog?.('hide', [shape]);
      scene.onMove?.({ id: source.id, x: 160, y: 320, final: true });
      scene.onZone?.(shape);
      scene.onSelect?.(source.id);
      const selected = useZoneTool.getState().selected;
      scene.zoneEdit?.onSelect(zone.id);
      expect(useZoneTool.getState().selected).toBe(selected);
    };
    const f = setup();
    await ready();
    expect(f.sent).toHaveLength(0);
    expect(useSelection.getState().tokenId).toBeNull();
    act(() => {
      scene.onMove?.({ id: source.id, x: 160, y: 320, final: true });
    });
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
  });
  it('keeps the same scene callback but reads updated token-to-character links', async () => {
    const f = setup();
    await ready();
    const click = scene.onSelect;
    act(() => {
      f.replaceSnapshot({ ...f.snapshot(), tokens: [{ ...source, character_id: null }] });
    });
    await waitFor(() => {
      expect(scene.tokens[0]?.token.character_id).toBeNull();
    });
    act(() => {
      click?.(source.id);
    });
    expect(useSelection.getState().tokenId).toBe(source.id);
    act(() => {
      f.replaceSnapshot({ ...f.snapshot(), tokens: [source] });
    });
    await waitFor(() => {
      expect(scene.tokens[0]?.token.character_id).toBe(hero.id);
    });
    act(() => {
      click?.(source.id);
    });
    expect(useSelection.getState()).toMatchObject({
      tokenId: null,
      characterId: hero.id,
      inspect: 'character',
    });
    expect(scene.onSelect).toBe(click);
    expect(scene.constructed).toHaveBeenCalledOnce();
  });
  it('keeps LWW move envelopes and gives each callback a fresh intent id', async () => {
    const f = setup();
    await ready();
    act(() => {
      scene.onMove?.({ id: source.id, x: 160, y: 320, final: true });
      scene.onMove?.({ id: source.id, x: 480, y: 640, final: true });
    });
    await waitFor(() => {
      expect(f.sent).toHaveLength(2);
    });
    expect(f.sent.map((e) => e.expected_version)).toEqual([null, null]);
    expect(f.sent[0]?.intent_id).not.toBe(f.sent[1]?.intent_id);
    expect(f.sent.map((e) => e.intent)).toEqual([
      { kind: 'move_token', id: source.id, x: 160, y: 320 },
      { kind: 'move_token', id: source.id, x: 480, y: 640 },
    ]);
  });
  it('serializes fog shapes and retains the starting map for the whole batch', async () => {
    const f = setup();
    await ready();
    let finish: (value: unknown) => void = () => {};
    let count = 0;
    f.respondWith(() =>
      ++count === 1
        ? new Promise((resolve) => {
            finish = resolve;
          })
        : { status: 'accepted', seq: 2 },
    );
    const second = { ...shape, x: 640 };
    act(() => {
      scene.onFog?.('hide', [shape, second]);
    });
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    act(() => {
      useSelection.setState({ mapId: id(2) });
    });
    await waitFor(() => {
      expect(scene.shown.at(-1)?.map).toBe(id(2));
    });
    act(() => {
      finish({ status: 'accepted', seq: 2 });
    });
    await waitFor(() => {
      expect(f.sent).toHaveLength(2);
    });
    expect(f.sent[0]?.intent).toMatchObject({
      kind: 'apply_fog',
      map_id: id(1),
      op: { kind: 'hide', shape },
    });
    expect(f.sent[1]?.intent).toMatchObject({
      kind: 'apply_fog',
      map_id: id(1),
      op: { kind: 'hide', shape: second },
    });
    act(() => {
      scene.onFog?.('reveal', [shape]);
    });
    await waitFor(() => {
      expect(f.sent).toHaveLength(3);
    });
    expect(f.sent[2]?.intent).toMatchObject({ kind: 'apply_fog', map_id: id(2) });
  });
  it('stops a rejected fog batch and allows the next callback', async () => {
    const f = setup();
    await ready();
    f.respondWith(() => ({ status: 'rejected', reason: { code: 'forbidden' } }));
    act(() => {
      scene.onFog?.('hide', [shape, shape]);
    });
    await screen.findByRole('alert');
    expect(f.sent).toHaveLength(1);
    f.respondWith(() => ({ status: 'accepted', seq: 2 }));
    act(() => {
      scene.onFog?.('reveal', [shape]);
    });
    await waitFor(() => {
      expect(f.sent).toHaveLength(2);
    });
  });
  it('keeps zone selection, original versions/null fields and current-scene rejection rollback', async () => {
    const f = setup();
    await ready();
    act(() => {
      scene.zoneEdit?.onSelect(zone.id);
    });
    expect(useZoneTool.getState().selected).toBe(zone.id);
    f.respondWith(() => ({ status: 'rejected', reason: { code: 'forbidden' } }));
    act(() => {
      scene.zoneEdit?.onEdit(zone, { shape });
    });
    await waitFor(() => {
      expect(scene.clearZoneOverride).toHaveBeenCalledOnce();
    });
    expect(f.sent[0]).toMatchObject({
      expected_version: 7,
      intent: { kind: 'update_zone', id: zone.id, name: null, shape, label: null },
    });
  });
  it('renames only after the deferred rename callback', async () => {
    const f = setup();
    await ready();
    act(() => {
      scene.zoneEdit?.onRename(zone.id);
    });
    expect(screen.queryByRole('textbox', { name: 'Zone name' })).not.toBeInTheDocument();
    expect(await screen.findByRole('textbox', { name: 'Zone name' })).toHaveValue('Zone');
    expect(f.sent).toHaveLength(0);
  });
  it('keeps image errors visible across map renders and logs the original message', async () => {
    setup();
    await ready();
    act(() => {
      scene.loadError?.(new Error('tile'));
    });
    await screen.findByRole('alert');
    expect(scene.logs).toContainEqual({
      level: 'error',
      message: 'map images failed to load: Error: tile',
    });
    act(() => {
      useSelection.setState({ mapId: id(2) });
    });
    await waitFor(() => {
      expect(scene.shown.at(-1)?.map).toBe(id(2));
    });
    expect(screen.getByRole('alert')).toBeInTheDocument();
  });
  it('reports renderer failure without creating a scene', async () => {
    scene.rendererError = new Error('gpu');
    const f = setup();
    await screen.findByRole('alert');
    expect(scene.constructed).not.toHaveBeenCalled();
    expect(scene.logs).toContainEqual({
      level: 'error',
      message: 'map renderer failed to start: Error: gpu',
    });
    f.unmount();
    expect(scene.destroy).not.toHaveBeenCalled();
  });
});
