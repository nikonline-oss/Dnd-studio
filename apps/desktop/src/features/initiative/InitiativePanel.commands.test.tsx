import { act, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { id, token, combatant, combat, setupInitiative } from './initiativeTestSetup';
import { useSelection } from '@/shared/state/selection';

afterEach(() => {
  useSelection.getState().reset();
});
const accepted = { status: 'accepted', seq: 2 };
const rejected = { status: 'rejected', reason: { code: 'forbidden' } };
const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;

describe('initiative command sequences', () => {
  it('starts then adds captured map tokens one at a time with shared combat id and lazy unique ids', async () => {
    const f = setupInitiative('gm', null, [], {
      extra: {
        tokens: [
          { ...token(2, 'tokens'), name: '   ' },
          { ...token(3, 'gm'), name: '  Trimmed  ' },
          token(4, 'background'),
          { ...token(5, 'tokens'), map_id: 'elsewhere' },
        ],
      },
    });
    const releases: ((v: unknown) => void)[] = [];
    f.respondWith(
      () =>
        new Promise((resolve) => {
          releases.push(resolve);
        }),
    );
    await userEvent.click(await screen.findByRole('button', { name: 'Start combat' }));
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    const start = f.sent[0]?.intent;
    if (start?.kind !== 'start_combat') throw Error('missing start');
    expect(start).toEqual({
      kind: 'start_combat',
      id: expect.stringMatching(uuid) as unknown,
      map_id: id(1),
    });
    expect(f.sent[0]?.expected_version).toBeNull();
    expect(screen.getByRole('button', { name: 'Start combat' })).toBeDisabled();
    await act(async () => {
      f.replaceSnapshot({
        ...f.snapshot,
        tokens: f.snapshot.tokens.map((t) => ({ ...t, name: 'Changed' })),
      });
      await Promise.resolve();
    });
    releases[0]?.(accepted);
    await waitFor(() => {
      expect(f.sent).toHaveLength(2);
    });
    expect(f.sent[1]?.intent).toEqual({
      kind: 'add_combatant',
      id: expect.stringMatching(uuid) as unknown,
      combat_id: start.id,
      token_id: id(2),
      character_id: null,
      name: 'Token',
    });
    releases[1]?.(accepted);
    await waitFor(() => {
      expect(f.sent).toHaveLength(3);
    });
    expect(f.sent[2]?.intent).toMatchObject({
      kind: 'add_combatant',
      combat_id: start.id,
      token_id: id(3),
      name: 'Trimmed',
    });
    expect(f.sent[2]?.expected_version).toBeNull();
    const ids = f.sent.map((e) => ('id' in e.intent ? e.intent.id : undefined));
    expect(new Set(ids).size).toBe(3);
    releases[2]?.(accepted);
  });
  it.each(['start', 'first-add'] as const)(
    'stops the remaining start sequence after %s rejects',
    async (at) => {
      const f = setupInitiative('gm', null);
      f.respondWith((e) =>
        e.intent.kind === 'start_combat' ? (at === 'start' ? rejected : accepted) : rejected,
      );
      await userEvent.click(await screen.findByRole('button', { name: 'Start combat' }));
      expect(await screen.findByRole('alert')).toHaveTextContent('You are not allowed to do this');
      expect(f.sent).toHaveLength(at === 'start' ? 1 : 2);
      expect(screen.getByRole('button', { name: 'Start combat' })).toBeEnabled();
    },
  );
  it('rolls captured unrolled versions in order and stops after the first rejection', async () => {
    const f = setupInitiative('gm', combat(null), [
      combatant(5, null),
      combatant(3, null),
      combatant(7, null),
      combatant(2, 14),
    ]);
    let release: (v: unknown) => void = () => {};
    f.respondWith((e) =>
      e.intent.kind === 'roll_initiative' && e.intent.id === id(103)
        ? new Promise((resolve) => {
            release = resolve;
          })
        : rejected,
    );
    await userEvent.click(await screen.findByRole('button', { name: 'Roll for all' }));
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]).toMatchObject({
      intent: { kind: 'roll_initiative', id: id(103) },
      expected_version: 3,
    });
    await act(async () => {
      f.replaceSnapshot({
        ...f.snapshot,
        combatants: f.snapshot.combatants.map((c) => ({ ...c, version: 9 })),
      });
      await Promise.resolve();
    });
    release(accepted);
    expect(await screen.findByRole('alert')).toHaveTextContent('You are not allowed to do this');
    expect(f.sent).toHaveLength(2);
    expect(f.sent[1]).toMatchObject({
      intent: { kind: 'roll_initiative', id: id(105) },
      expected_version: 3,
    });
  });
  it.each(['end', 'remove'] as const)(
    'keeps %s confirmation and current callback version after a snapshot update',
    async (action) => {
      const f = setupInitiative('gm', combat(null), [combatant(3, 9)]);
      await userEvent.click(
        await screen.findByRole('button', {
          name: action === 'end' ? 'End combat' : 'Remove Goblin 3 from combat',
        }),
      );
      expect(f.sent).toHaveLength(0);
      await act(async () => {
        f.replaceSnapshot({
          ...f.snapshot,
          combats: f.snapshot.combats.map((c) => ({ ...c, version: 9 })),
          combatants: f.snapshot.combatants.map((c) => ({ ...c, version: 9 })),
        });
        await Promise.resolve();
      });
      await userEvent.click(
        screen.getByRole('button', { name: action === 'end' ? 'End combat?' : 'Delete?' }),
      );
      await waitFor(() => {
        expect(f.sent).toHaveLength(1);
      });
      expect(f.sent[0]).toMatchObject({
        expected_version: 9,
        intent: {
          kind: action === 'end' ? 'end_combat' : 'remove_combatant',
          id: action === 'end' ? id(50) : id(103),
        },
      });
    },
  );
  it('keeps next-turn pending and rejection separate from panel commands', async () => {
    const f = setupInitiative('gm', combat(null), [combatant(3, 9)]);
    let release: (v: unknown) => void = () => {};
    f.respondWith((e) =>
      e.intent.kind === 'next_turn'
        ? new Promise((resolve) => {
            release = resolve;
          })
        : accepted,
    );
    await userEvent.click(await screen.findByRole('button', { name: 'First turn' }));
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(screen.getByRole('button', { name: 'First turn' })).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Roll initiative for Goblin 3' })).toBeEnabled();
    expect(f.sent[0]).toMatchObject({
      intent: { kind: 'next_turn', combat_id: id(50) },
      expected_version: 7,
    });
    release(rejected);
    expect(await screen.findByRole('alert')).toHaveTextContent('You are not allowed to do this');
    expect(screen.getByRole('button', { name: 'First turn' })).toBeEnabled();
  });
});
