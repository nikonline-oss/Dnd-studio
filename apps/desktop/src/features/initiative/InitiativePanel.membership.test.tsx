import { act, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { combatant, combat, id, token, setupInitiative } from './initiativeTestSetup';
import type { CharacterDto, CombatantDto, Role, TokenDto } from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';

const npc: CharacterDto = {
  id: 'dead-npc',
  name: 'Fallen NPC',
  kind: 'npc',
  owner: null,
  status: 'active',
  sheet_json: '{}',
  version: 1,
};
const member = { ...combatant(3, null, npc.id), name: npc.name };
function setupMembership(
  tokens: TokenDto[] = [token(3, 'tokens', npc.id)],
  extraMembers: CombatantDto[] = [],
  role: Role = 'gm',
) {
  return setupInitiative(role, combat(null), [member, ...extraMembers], {
    extra: {
      tokens,
      characters: [npc],
      rules_view: { characters: [{ character: npc.id, life: 'dead' }] },
    },
  });
}
afterEach(() => {
  useSelection.getState().reset();
});
describe('initiative membership before display filtering', () => {
  it.each(['gm', 'co_gm'] as const)(
    'does not offer an existing dead NPC token for %s',
    async (role) => {
      setupMembership(undefined, [], role);
      await screen.findByText('No combatants yet');
      expect(screen.queryByRole('button', { name: /^Add \d+ tokens?$/ })).not.toBeInTheDocument();
      expect(screen.queryByText(npc.name)).not.toBeInTheDocument();
    },
  );
  it('counts only genuinely new map tokens while keeping the dead NPC hidden', async () => {
    setupMembership([
      token(3, 'tokens', npc.id),
      token(5, 'tokens'),
      token(4, 'background'),
      token(6, 'gm'),
    ]);
    await screen.findByText('No combatants yet');
    expect(screen.getByRole('button', { name: 'Add 2 tokens' })).toBeInTheDocument();
    expect(screen.queryByText(npc.name)).not.toBeInTheDocument();
  });
  it('adds new tokens after the dead member in map order without a duplicate rejection blocking the sequence', async () => {
    const f = setupMembership([
      token(3, 'tokens', npc.id),
      token(6, 'gm'),
      token(4, 'background'),
      token(5, 'tokens'),
    ]);
    f.respondWith((e) =>
      e.intent.kind === 'add_combatant' && e.intent.token_id === id(3)
        ? { status: 'rejected', reason: { code: 'already_exists' } }
        : { status: 'accepted', seq: 2 },
    );
    await userEvent.click(await screen.findByRole('button', { name: /^Add \d+ tokens?$/ }));
    await waitFor(() => {
      expect(f.sent).toHaveLength(2);
    });
    expect(
      f.sent.map((e) => (e.intent.kind === 'add_combatant' ? e.intent.token_id : null)),
    ).toEqual([id(6), id(5)]);
    expect(
      f.sent.every(
        (e) =>
          e.expected_version === null &&
          e.intent.kind === 'add_combatant' &&
          e.intent.combat_id === id(50),
      ),
    ).toBe(true);
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });
  it('uses only the current combat membership, handles null token ids and excludes background and other-map tokens', async () => {
    const f = setupMembership(
      [
        token(3, 'tokens', npc.id),
        token(5, 'tokens'),
        token(4, 'background'),
        { ...token(6, 'tokens'), map_id: id(9) },
      ],
      [
        { ...combatant(8, 11), token_id: null, name: 'Unbound' },
        { ...combatant(5, 18), combat_id: id(90), name: 'Other combat member' },
      ],
    );
    await screen.findByText('Unbound');
    const before = structuredClone(f.snapshot);
    expect(screen.queryByText('Other combat member')).not.toBeInTheDocument();
    expect(screen.queryByText(npc.name)).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Add 1 token' }));
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]?.intent).toMatchObject({
      kind: 'add_combatant',
      combat_id: id(50),
      token_id: id(5),
    });
    expect(f.snapshot).toEqual(before);
  });
  it('offers a dead token again only after its actual membership is removed from a fresh snapshot', async () => {
    const f = setupMembership();
    await screen.findByText('No combatants yet');
    expect(screen.queryByRole('button', { name: /^Add \d+ tokens?$/ })).not.toBeInTheDocument();
    await act(async () => {
      f.replaceSnapshot({ ...f.snapshot, combatants: [] });
      await Promise.resolve();
    });
    await userEvent.click(await screen.findByRole('button', { name: 'Add 1 token' }));
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]?.intent).toMatchObject({
      kind: 'add_combatant',
      token_id: id(3),
      character_id: npc.id,
    });
  });
});
