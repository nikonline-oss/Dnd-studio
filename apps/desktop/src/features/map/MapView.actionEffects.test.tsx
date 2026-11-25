import { id, scene } from './mapViewTestSetup';
import { eligibility, setupActions, source, target } from './mapActionTestSetup';
import { act, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useSettings } from '@/shared/settings/settings';
import { useActionAim } from '@/shared/state/actionAim';
import { useSelection } from '@/shared/state/selection';
import type { ActionPresentation } from '@/shared/ipc/client';

const visual = (map = id(1), at_ms = 1000): ActionPresentation => ({
  source: source.id,
  map,
  label: 'Effect',
  x: 560,
  y: 560,
  radius_cells: 1,
  at_ms,
  visual: { color: '#ff6600', duration_ms: 100 },
});
function clock() {
  const now = vi.spyOn(Date, 'now').mockReturnValue(1000);
  const timers = new Map<Parameters<typeof window.clearInterval>[0], () => void>();
  let nextId = 0;
  vi.spyOn(window, 'setInterval').mockImplementation((handler, delay) => {
    expect(delay).toBe(50);
    if (typeof handler !== 'function') throw Error('function timer expected');
    timers.set(++nextId, handler as () => void);
    return nextId as unknown as ReturnType<typeof window.setInterval>;
  });
  vi.spyOn(window, 'clearInterval').mockImplementation((id) => {
    if (id !== undefined) timers.delete(id);
  });
  const tick = (time: number) => {
    now.mockReturnValue(time);
    act(() => {
      for (const run of [...timers.values()]) run();
    });
  };
  return { tick, timers };
}
beforeEach(() => {
  useSettings.setState({ pluginEffects: true, pluginEffectOpacity: 0.8 });
});
afterEach(() => {
  vi.restoreAllMocks();
  useSettings.setState({ pluginEffects: true, pluginEffectOpacity: 0.8 });
});

describe('map plugin effects and lookup policies', () => {
  it('draws immediately, filters by map and stops its 50ms timer at expiry', async () => {
    const time = clock(),
      shown = visual();
    const f = setupActions({
      extra: { plugin_runtime: { movements: [], visuals: [shown, visual(id(2))] } },
    });
    await f.ready();
    expect(scene.showPluginEffects.mock.calls.at(-1)).toEqual([[shown], 70, 0.8]);
    expect(time.timers.size).toBe(1);
    const count = scene.showPluginEffects.mock.calls.length;
    time.tick(1050);
    expect(scene.showPluginEffects).toHaveBeenCalledTimes(count + 1);
    time.tick(1100);
    expect(time.timers.size).toBe(0);
    time.tick(1200);
    expect(scene.showPluginEffects).toHaveBeenCalledTimes(count + 2);
  });
  it('clears and restarts the timer when effect settings change', async () => {
    const time = clock();
    const f = setupActions({ extra: { plugin_runtime: { movements: [], visuals: [visual()] } } });
    await f.ready();
    act(() => {
      useSettings.getState().update({ pluginEffects: false });
    });
    await waitFor(() => {
      expect(scene.showPluginEffects.mock.calls.at(-1)).toEqual([[], 70, 0.8]);
    });
    expect(time.timers.size).toBe(0);
    act(() => {
      useSettings.getState().update({ pluginEffects: true, pluginEffectOpacity: 0.3 });
    });
    await waitFor(() => {
      expect(scene.showPluginEffects.mock.calls.at(-1)?.[2]).toBe(0.3);
    });
    expect(time.timers.size).toBe(1);
    f.unmount();
    expect(time.timers.size).toBe(0);
  });
  it('replaces the map timer and cleans it on unmount', async () => {
    const time = clock(),
      other = visual(id(2));
    const f = setupActions({
      extra: { plugin_runtime: { movements: [], visuals: [visual(), other] } },
    });
    await f.ready();
    act(() => {
      useSelection.setState({ mapId: id(2) });
    });
    await waitFor(() => {
      expect(scene.showPluginEffects.mock.calls.at(-1)).toEqual([[other], 70, 0.8]);
    });
    expect(time.timers.size).toBe(1);
    f.unmount();
    expect(time.timers.size).toBe(0);
    const count = scene.showPluginEffects.mock.calls.length;
    time.tick(1050);
    expect(scene.showPluginEffects).toHaveBeenCalledTimes(count);
    expect(scene.showPluginRange.mock.calls.at(-1)).toEqual([0, 0, 0, false]);
  });
  it('uses aim-source eligibility independently of the selected token', async () => {
    const f = setupActions();
    await f.ready();
    f.update({
      rules_view: {
        tokens: [
          { token: source.id, actions: [eligibility(f.chosen)] },
          {
            token: target.id,
            actions: [
              eligibility(f.chosen, { enabled: false, reason: 'resources', range_cells: 9 }),
            ],
          },
        ],
      },
    });
    act(() => {
      useActionAim.getState().setAim({
        source: target.id,
        mapId: id(1),
        action: f.chosen,
        point: { x: target.x, y: target.y, target: target.id },
      });
    });
    expect(await screen.findByRole('button', { name: 'Strike' })).toBeEnabled();
    expect(screen.getByRole('button', { name: 'Apply' })).toBeDisabled();
    expect(scene.showPluginRange.mock.calls.at(-1)).toEqual([175, 35, 630, false]);
    expect(screen.getByText(/9/)).toBeInTheDocument();
  });
  it('keeps range overlay zero when the source is missing while the status uses aim-source metadata', async () => {
    const f = setupActions();
    await f.ready();
    f.update({
      rules_view: {
        tokens: [{ token: id(88), actions: [eligibility(f.chosen, { range_cells: 9 })] }],
      },
    });
    act(() => {
      useActionAim
        .getState()
        .setAim({ source: id(88), mapId: id(1), action: f.chosen, point: null });
    });
    expect(await screen.findByText(/9/)).toBeInTheDocument();
    expect(scene.showPluginRange.mock.calls.at(-1)).toEqual([0, 0, 0, false]);
  });
});
