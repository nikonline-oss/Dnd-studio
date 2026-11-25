import { scene, id } from './mapViewTestSetup';
import {
  action,
  eligibility,
  hero,
  plugin,
  setupActions,
  source,
  target,
} from './mapActionTestSetup';
import { act, fireEvent, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { useActionAim } from '@/shared/state/actionAim';
import { useSelection } from '@/shared/state/selection';

describe('map action choices and confirmation', () => {
  it.each([
    ['gm', true, true],
    ['co_gm', false, true],
    ['player', true, true],
    ['player', false, false],
    ['spectator', true, false],
  ] as const)('checks ownership for %s (owner=%s)', async (role, owner, allowed) => {
    const f = setupActions({
      role,
      extra: { characters: [{ ...hero, owner: owner ? id(99) : id(98) }] },
    });
    await f.ready();
    if (allowed) expect(await screen.findByRole('button', { name: 'Strike' })).toBeEnabled();
    else expect(screen.queryByRole('button', { name: 'Strike' })).not.toBeInTheDocument();
  });
  it('keeps feature overrides, default flags, reaction filtering and dynamic sheet actions distinct', async () => {
    const actions = [
      action(),
      action({ id: 'hidden', label: 'Hidden', feature: 'off' }),
      action({ id: 'reaction', label: 'Reaction', reaction_only: true }),
      action({ id: 'on', label: 'Enabled feature', feature: 'on' }),
    ];
    const rules = plugin(actions);
    if (!rules.system) throw Error('missing system');
    rules.system.features = [
      { id: 'off', label: 'Off', description: '', default_enabled: false },
      { id: 'on', label: 'On', description: '', default_enabled: true },
    ];
    const sheet = action({ id: 'sheet:attacks:0:1', label: 'Sheet attack', reaction_only: true });
    const f = setupActions({
      extra: {
        plugins: [rules],
        rules_view: {
          tokens: [
            {
              token: source.id,
              actions: [
                eligibility(action()),
                eligibility(action({ id: 'on' })),
                eligibility(sheet, {
                  sheet_action: { collection: 'attacks', index: 0, action: sheet },
                }),
              ],
            },
          ],
        },
      },
    });
    await f.ready();
    expect(await screen.findByRole('button', { name: 'Enabled feature' })).toBeEnabled();
    expect(screen.getByRole('button', { name: 'Sheet attack' })).toBeEnabled();
    expect(screen.queryByRole('button', { name: 'Hidden' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Reaction' })).not.toBeInTheDocument();
    f.update({ plugins: [{ ...rules, feature_settings: { off: true, on: false } }] });
    expect(await screen.findByRole('button', { name: 'Hidden' })).toBeDisabled();
    expect(screen.queryByRole('button', { name: 'Enabled feature' })).not.toBeInTheDocument();
  });
  it('reads fresh eligibility and ownership from the snapshot', async () => {
    const f = setupActions({ role: 'player' });
    await f.ready();
    expect(await screen.findByRole('button', { name: 'Strike' })).toBeEnabled();
    f.update({
      rules_view: {
        tokens: [
          {
            token: source.id,
            actions: [eligibility(f.chosen, { enabled: false, reason: 'resources' })],
          },
        ],
      },
    });
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Strike' })).toBeDisabled();
    });
    expect(screen.getByRole('button', { name: 'Strike' })).toHaveAttribute('title');
    f.update({ characters: [{ ...hero, owner: id(98) }] });
    await waitFor(() => {
      expect(screen.queryByRole('button', { name: 'Strike' })).not.toBeInTheDocument();
    });
  });
  it('locks only left canvas presses and keeps hover separate from lock', async () => {
    const f = setupActions();
    await f.ready();
    await userEvent.click(await screen.findByRole('button', { name: 'Strike' }));
    f.pointer('pointermove', 175, 35);
    expect(useActionAim.getState().aim?.point).toBeNull();
    expect(f.pointer('pointerdown', 175, 35, 1).defaultPrevented).toBe(false);
    f.pointer('pointerdown', 175, 35, 0, f.root);
    expect(useActionAim.getState().aim?.point).toBeNull();
    expect(f.pointer('pointerdown', 175, 35).defaultPrevented).toBe(true);
    expect(useActionAim.getState().aim?.point).toMatchObject({
      x: 2800,
      y: 560,
      target: target.id,
      valid: true,
    });
    const locked = scene.showPluginArea.mock.calls.at(-1);
    f.pointer('pointermove', 240, 240);
    expect(scene.showPluginArea.mock.calls.at(-1)).toEqual(locked);
    expect(f.sent).toHaveLength(0);
    await userEvent.click(screen.getByRole('button', { name: 'Choose again' }));
    expect(useActionAim.getState().aim?.point).toBeNull();
  });
  it.each(['euclidean', 'chebyshev'] as const)('checks diagonal range with %s', async (metric) => {
    const f = setupActions({
      chosen: action({ distance_metric: metric }),
      extra: { tokens: [source, { ...target, y: 2800 }] },
    });
    await f.ready();
    await userEvent.click(await screen.findByRole('button', { name: 'Strike' }));
    f.pointer('pointerdown', 175, 175);
    expect(useActionAim.getState().aim?.point?.valid).toBe(metric === 'chebyshev');
    expect(screen.getByRole('button', { name: 'Apply' }).hasAttribute('disabled')).toBe(
      metric !== 'chebyshev',
    );
  });
  it('keeps reach tolerance for scaled tokens', async () => {
    const chosen = action();
    const f = setupActions({
      chosen,
      extra: {
        tokens: [{ ...source, scale: 3 }, target],
        rules_view: {
          tokens: [{ token: source.id, actions: [eligibility(chosen, { range_cells: 1 })] }],
        },
      },
    });
    await f.ready();
    await userEvent.click(await screen.findByRole('button', { name: 'Strike' }));
    f.pointer('pointerdown', 175, 35);
    expect(useActionAim.getState().aim?.point?.valid).toBe(true);
  });
  it.each([null, 1])('requires a token for a non-area action (radius=%s)', async (radius) => {
    const f = setupActions({ chosen: action({ radius_cells: radius }) });
    await f.ready();
    await userEvent.click(await screen.findByRole('button', { name: 'Strike' }));
    f.pointer('pointerdown', 100, 100);
    expect(useActionAim.getState().aim?.point?.target).toBeNull();
    expect(screen.getByRole('button', { name: 'Apply' }).hasAttribute('disabled')).toBe(
      radius === null,
    );
  });
  it('uses canvas offsets, clamps the area point and rounds Units16', async () => {
    const f = setupActions({ chosen: action({ radius_cells: 1 }) });
    await f.ready();
    vi.spyOn(f.canvas, 'getBoundingClientRect').mockReturnValue(new DOMRect(10, 20, 800, 600));
    await userEvent.click(await screen.findByRole('button', { name: 'Strike' }));
    f.pointer('pointerdown', 22.34, 9000);
    expect(useActionAim.getState().aim?.point).toMatchObject({ x: 197, y: 48000 });
  });
  it('selects self without a canvas press and sends only after Apply', async () => {
    const f = setupActions({ chosen: action({ target_self: true }) });
    await f.ready();
    await userEvent.click(await screen.findByRole('button', { name: 'Strike' }));
    expect(useActionAim.getState().aim?.point).toEqual({
      x: source.x,
      y: source.y,
      target: source.id,
    });
    expect(f.sent).toHaveLength(0);
    await userEvent.click(screen.getByRole('button', { name: 'Apply' }));
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]?.intent).toEqual({
      kind: 'execute_plugin_action',
      source: source.id,
      action: 'strike',
      target: source.id,
      x: source.x,
      y: source.y,
    });
    await waitFor(() => {
      expect(useActionAim.getState().aim).toBeNull();
    });
  });
  it('scopes aim to the map and preserves Escape/combat cancellation', async () => {
    const f = setupActions({
      extra: {
        combats: [
          { id: id(60), map_id: id(1), round: 1, turn: null, version: 1 },
          { id: id(61), map_id: id(2), round: 1, turn: null, version: 1 },
        ],
      },
    });
    await f.ready();
    await userEvent.click(await screen.findByRole('button', { name: 'Strike' }));
    await waitFor(() => {
      expect(scene.combatMovement.at(-1)).toBe(false);
    });
    act(() => {
      useSelection.setState({ mapId: id(2) });
    });
    await waitFor(() => {
      expect(scene.combatMovement.at(-1)).toBe(true);
    });
    expect(useActionAim.getState().aim?.mapId).toBe(id(1));
    expect(screen.queryByRole('button', { name: 'Apply' })).not.toBeInTheDocument();
    fireEvent.keyDown(window, { key: 'Escape' });
    expect(useActionAim.getState().aim).toBeNull();
    expect(scene.cancelMovement).toHaveBeenCalledOnce();
  });
  it('shares pending state with the host and clears aim after success', async () => {
    const f = setupActions({ chosen: action({ radius_cells: 1 }) });
    await f.ready();
    let finish: (value: unknown) => void = () => {};
    f.respondWith(
      () =>
        new Promise((resolve) => {
          finish = resolve;
        }),
    );
    await userEvent.click(await screen.findByRole('button', { name: 'Strike' }));
    f.pointer('pointerdown', 100, 100);
    await userEvent.click(screen.getByRole('button', { name: 'Apply' }));
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(screen.getByRole('button', { name: 'Apply' })).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Choose again' })).toBeDisabled();
    expect(document.querySelector('.fog-toolbar button[disabled]')).not.toBeNull();
    act(() => {
      finish({ status: 'accepted', seq: 2 });
    });
    await waitFor(() => {
      expect(useActionAim.getState().aim).toBeNull();
    });
    expect(scene.showPluginArea.mock.calls.at(-1)).toEqual([0, 0, 0, '#ffffff']);
  });
  it('keeps aim and exposes the shared mutation error after rejection', async () => {
    const f = setupActions({ chosen: action({ target_self: true }) });
    await f.ready();
    f.respondWith(() => ({ status: 'rejected', reason: { code: 'forbidden' } }));
    await userEvent.click(await screen.findByRole('button', { name: 'Strike' }));
    await userEvent.click(screen.getByRole('button', { name: 'Apply' }));
    expect(await screen.findByRole('alert')).toBeInTheDocument();
    expect(useActionAim.getState().aim?.point?.target).toBe(source.id);
  });
});
