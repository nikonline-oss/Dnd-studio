import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { ME, id, token, combatant, combat, setupInitiative } from './initiativeTestSetup';
import { useSelection } from '@/shared/state/selection';

afterEach(() => {
  useSelection.getState().reset();
});
describe('initiative scope and roster', () => {
  it.each(['gm', 'co_gm', 'player', 'spectator'] as const)(
    'keeps no-combat controls for %s',
    async (role) => {
      setupInitiative(role, null);
      if (role === 'gm' || role === 'co_gm')
        expect(await screen.findByRole('button', { name: 'Start combat' })).toBeEnabled();
      else {
        expect(await screen.findByText('No combat on this map')).toBeInTheDocument();
        expect(screen.queryByRole('button')).not.toBeInTheDocument();
      }
    },
  );
  it.each(['gm', 'co_gm', 'player', 'spectator'] as const)(
    'shows no map for %s when none exists',
    async (role) => {
      setupInitiative(role, null, [], { extra: { maps: [] } });
      expect(await screen.findByText('Open a map to track initiative on it')).toBeInTheDocument();
      expect(screen.queryByRole('button')).not.toBeInTheDocument();
    },
  );
  it('keeps scoped map precedence, invalid scope and empty scope fallback across renders', async () => {
    const f = setupInitiative('gm', combat(null), [combatant(2, 12, 'c-mira')]);
    await screen.findByText('Mira');
    const map = f.snapshot.maps[0];
    if (!map) throw Error('missing map');
    await act(async () => {
      f.replaceSnapshot({
        ...f.snapshot,
        maps: [map, { ...map, id: id(9), name: 'Other' }],
        combats: [combat(null), { ...combat(null), id: id(90), map_id: id(9), round: 8 }],
        combatants: [
          ...f.snapshot.combatants,
          { ...combatant(8, 17), combat_id: id(90), name: 'Other fighter' },
        ],
        tokens: [...f.snapshot.tokens, { ...token(8, 'tokens'), map_id: id(9) }],
      });
      f.rerenderScope(id(9));
      await Promise.resolve();
    });
    expect(await screen.findByText('Other fighter')).toBeInTheDocument();
    expect(screen.getByText('Round 8')).toBeInTheDocument();
    expect(screen.queryByText('Mira')).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'First turn' }));
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]).toMatchObject({
      intent: { kind: 'next_turn', combat_id: id(90) },
      expected_version: 7,
    });
    f.rerenderScope('missing');
    expect(await screen.findByText('Open a map to track initiative on it')).toBeInTheDocument();
    f.rerenderScope('');
    expect(await screen.findByText('Mira')).toBeInTheDocument();
  });
  it('retains player fallback to a shared map while spectators have no implicit map', async () => {
    const f = setupInitiative('player', combat(null), [], { noSelection: true });
    expect(await screen.findByText('No combatants yet')).toBeInTheDocument();
    await act(async () => {
      f.replaceRole('spectator');
      await Promise.resolve();
    });
    expect(await screen.findByText('Open a map to track initiative on it')).toBeInTheDocument();
  });
  it('preserves dead PC display and the filtered roster used by add/roll commands', async () => {
    const deadNpc = {
      id: 'npc',
      name: 'Dead NPC',
      kind: 'npc' as const,
      owner: null,
      status: 'active' as const,
      sheet_json: '{}',
      version: 1,
    };
    const deadPc = { ...deadNpc, id: 'pc', name: 'Dead PC', kind: 'pc' as const, owner: ME };
    const f = setupInitiative(
      'gm',
      combat(id(103)),
      [
        { ...combatant(2, null, 'pc'), name: 'Dead PC' },
        { ...combatant(3, null, 'npc'), name: 'Dead NPC' },
      ],
      {
        extra: {
          tokens: [token(2, 'tokens', 'pc'), token(3, 'tokens', 'npc'), token(4, 'background')],
          characters: [deadNpc, deadPc],
          rules_view: {
            characters: [
              { character: 'pc', life: 'dead' },
              { character: 'npc', life: 'dead' },
            ],
          },
        },
      },
    );
    expect(await screen.findByText('Dead PC · Dead')).toBeInTheDocument();
    expect(screen.queryByText('Dead NPC')).not.toBeInTheDocument();
    expect(screen.getByText('Roll initiative, then start the first turn')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Roll for all' }));
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]?.intent).toEqual({ kind: 'roll_initiative', id: id(102) });
    await userEvent.click(screen.getByRole('button', { name: 'Add 1 token' }));
    await waitFor(() => {
      expect(f.sent).toHaveLength(2);
    });
    // Existing behavior: a dead NPC excluded from order is offered again; changing that needs owner approval.
    expect(f.sent[1]?.intent).toMatchObject({
      kind: 'add_combatant',
      token_id: id(3),
      combat_id: id(50),
    });
  });
  it('keeps tie order, empty initiative, active marker and ownership changes', async () => {
    const f = setupInitiative('player', combat(id(102)), [
      combatant(3, 10),
      combatant(2, 10, 'c-mira'),
      combatant(5, null),
    ]);
    const rows = await screen.findAllByRole('listitem');
    expect(rows.map((r) => within(r).getByText(/Mira|Goblin/).textContent)).toEqual([
      'Mira',
      'Goblin 3',
      'Goblin 5',
    ]);
    expect(rows[0]).toHaveAttribute('aria-current', 'step');
    expect(within(rows[2] ?? document.body).getByText('—')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Next turn' })).toBeInTheDocument();
    await act(async () => {
      f.replaceSnapshot({
        ...f.snapshot,
        characters: f.snapshot.characters.map((c) => ({ ...c, owner: 'other' })),
      });
      await Promise.resolve();
    });
    await waitFor(() => {
      expect(screen.queryByRole('button', { name: 'Next turn' })).not.toBeInTheDocument();
    });
    expect(
      screen.queryByRole('button', { name: 'Roll initiative for Mira' }),
    ).not.toBeInTheDocument();
  });
});
