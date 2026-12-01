import { fireEvent, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { CharacterEditor } from './CharacterEditor';
import { character, ME, readyCharacters } from './characterListTestSetup';
import type { PluginDto } from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';
vi.mock('@/shared/ui/CodeEditor', async () => ({
  CodeEditor: (await import('./characterTestCodeEditor')).TestCharacterCodeEditor,
}));
afterEach(() => {
  useSelection.getState().reset();
});

const plugin: PluginDto = {
  id: 'rules',
  version: '1',
  name: 'Rules',
  kind: 'system',
  license: 'MIT',
  attribution: null,
  archive_sha256: 'a'.repeat(64),
  system: {
    sheet_schema: { type: 'object', properties: { hp: { type: 'integer', default: 10 } } },
    sheet_layout: {
      type: 'section',
      children: [
        { type: 'field', path: 'hp', label: 'Hit points' },
        { type: 'roll', roll: 'hit' },
      ],
    },
    creature_sheet_layout: {
      type: 'section',
      children: [
        { type: 'field', path: 'hp', label: 'Creature hit points' },
        { type: 'roll', roll: 'hit' },
      ],
    },
    computed: {},
    initiative: '1d6',
    resources: [],
    health_thresholds: [75, 25, 0],
    rolls: [{ id: 'hit', label: 'Test roll', dice: '1d6' }],
    conditions: [{ id: 'prone', label: 'Prone' }],
    inventory: null,
  },
};
async function setup(role: 'gm' | 'co_gm' | 'player' = 'gm', kind: 'pc' | 'npc' = 'pc') {
  const c = character({ kind, owner: ME, status: 'active', conditions: ['prone'] });
  return readyCharacters({
    role,
    characters: [c],
    node: <CharacterEditor characterId={c.id} />,
    snapshot: { plugins: [plugin], system_plugin: 'rules' },
    ipcReply: (cmd) =>
      cmd === 'sheet_view' ? { computed: {}, resources: [], modifiers: [] } : undefined,
  });
}

describe('system sheet branches and shared character updates', () => {
  it.each([
    ['gm', 'pc', 'Hit points'],
    ['co_gm', 'npc', 'Creature hit points'],
    ['player', 'pc', 'Hit points'],
  ] as const)(
    'keeps %s/%s layout, raw gate and system update packet',
    async (role, kind, label) => {
      const f = await setup(role, kind);
      const input = await screen.findByLabelText(label);
      expect(input).toHaveValue('10');
      expect(screen.queryByText('Sheet as JSON') !== null).toBe(role !== 'player');
      expect(screen.queryByRole('textbox', { name: 'Sheet (JSON)' }) !== null).toBe(
        role !== 'player',
      );
      expect(screen.getByText('Items', { selector: 'summary' })).toBeInTheDocument();
      fireEvent.change(input, { target: { value: '12' } });
      fireEvent.blur(input);
      await waitFor(() => {
        expect(f.sent).toHaveLength(1);
      });
      expect(f.sent[0]).toMatchObject({
        expected_version: 4,
        intent: {
          kind: 'update_character',
          id: character().id,
          name: null,
          sheet_json: '{"hp":12}',
        },
      });
    },
  );
  it('uses the fresh system DTO version and preserves conditions and roll packet paths', async () => {
    const f = await setup();
    f.replaceCharacters([character({ version: 22, status: 'active', conditions: ['prone'] })]);
    await waitFor(() => {
      expect(
        f.client.getQueryData<{ characters: { version: number }[] }>(['snapshot'])?.characters[0]
          ?.version,
      ).toBe(22);
    });
    await userEvent.click(screen.getByRole('button', { name: 'Remove Prone' }));
    expect(f.sent[0]).toMatchObject({
      expected_version: 22,
      intent: { kind: 'set_conditions', id: character().id, conditions: [] },
    });
    await userEvent.click(screen.getByRole('button', { name: /Test roll/ }));
    expect(f.sent[1]).toMatchObject({
      expected_version: null,
      intent: {
        kind: 'roll_dice',
        expression: '1d6',
        hidden: false,
        character_id: character().id,
        roll: 'hit',
      },
    });
    const input = screen.getByLabelText('Hit points');
    fireEvent.change(input, { target: { value: '13' } });
    fireEvent.blur(input);
    await waitFor(() => {
      expect(f.sent).toHaveLength(3);
    });
    expect(f.sent[2]?.expected_version).toBe(22);
  });
  it.each(['gm', 'player'] as const)('keeps inventory GiveItem gate for %s', async (role) => {
    if (!plugin.system) throw Error('missing rules fixture');
    const c = character({ status: 'active' });
    const f = await readyCharacters({
      role,
      characters: [c],
      node: <CharacterEditor characterId={c.id} />,
      snapshot: {
        plugins: [
          {
            ...plugin,
            system: { ...plugin.system, inventory: { path: 'inventory', name_field: 'name' } },
          },
        ],
        system_plugin: 'rules',
      },
      ipcReply: (cmd) =>
        cmd === 'sheet_view' ? { computed: {}, resources: [], modifiers: [] } : undefined,
    });
    expect(f.container.querySelector('.give-item') !== null).toBe(role === 'gm');
    expect(f.sent).toHaveLength(0);
  });
});
