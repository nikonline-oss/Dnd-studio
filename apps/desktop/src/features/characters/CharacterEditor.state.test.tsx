import { act, fireEvent, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { CharacterEditor } from './CharacterEditor';
import { character, ME, OTHER, readyCharacters } from './characterListTestSetup';
import { useSelection } from '@/shared/state/selection';
vi.mock('@/shared/ui/CodeEditor', async () => ({
  CodeEditor: (await import('./characterTestCodeEditor')).TestCharacterCodeEditor,
}));
afterEach(() => {
  useSelection.getState().reset();
});

describe('character editor identity and permissions', () => {
  it('uses selected id, explicit override, center class/open button and missing entry hint', async () => {
    const c = character(),
      other = character({ id: 'other', name: 'Other' });
    act(() => {
      useSelection.getState().selectCharacter(c.id);
    });
    const f = await readyCharacters({ characters: [c, other], node: <CharacterEditor /> });
    expect(screen.getByText('Aria')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Open the sheet in a tab' }));
    expect(useSelection.getState().active).toEqual({ kind: 'character', id: c.id });
    f.rerenderNode(<CharacterEditor characterId="other" />);
    expect(screen.getByText('Other')).toBeInTheDocument();
    expect(screen.getByRole('region', { name: 'Character' })).toHaveClass('character-editor-tab');
    expect(
      screen.queryByRole('button', { name: 'Open the sheet in a tab' }),
    ).not.toBeInTheDocument();
    f.rerenderNode(<CharacterEditor characterId="missing" />);
    expect(screen.queryByRole('region', { name: 'Character' })).not.toBeInTheDocument();
    expect(f.container.querySelector('.inspector-empty')).toBeInTheDocument();
  });
  it.each([
    ['gm', OTHER, 'archived', true, true],
    ['co_gm', null, 'pending_approval', true, true],
    ['player', ME, 'draft', true, false],
    ['player', ME, 'active', true, false],
    ['player', ME, 'pending_approval', false, false],
    ['player', ME, 'archived', false, false],
    ['player', OTHER, 'draft', false, false],
    ['spectator', OTHER, 'active', false, false],
  ] as const)(
    'preserves metadata/raw edit gates for %s/%s/%s',
    async (role, owner, status, edits, gm) => {
      const c = character({ owner, status });
      const f = await readyCharacters({
        role,
        characters: [c],
        node: <CharacterEditor characterId={c.id} />,
      });
      fireEvent.doubleClick(screen.getByText('Aria'));
      expect(screen.queryByRole('textbox', { name: 'Rename' }) !== null).toBe(edits);
      expect(screen.queryByRole('button', { name: 'Save sheet' }) !== null).toBe(edits);
      expect(screen.queryByRole('combobox', { name: 'Owner' }) !== null).toBe(gm);
      expect(f.sent).toHaveLength(0);
    },
  );
  it('renames with trim/current version and preserves null sheet_json', async () => {
    const c = character();
    const f = await readyCharacters({ node: <CharacterEditor characterId={c.id} /> });
    fireEvent.doubleClick(screen.getByText('Aria'));
    const input = screen.getByRole('textbox', { name: 'Rename' });
    fireEvent.change(input, { target: { value: '  Renamed  ' } });
    f.replaceCharacters([{ ...c, version: 22 }]);
    await waitFor(() => {
      expect(screen.getByRole('textbox', { name: 'Sheet (JSON)' })).toBeInTheDocument();
    });
    expect(screen.getByRole('textbox', { name: 'Rename' })).toBe(input);
    // Wait for the new entry props, not a local input update.
    await waitFor(() => {
      expect(
        f.client.getQueryData<{ characters: { version: number }[] }>(['snapshot'])?.characters[0]
          ?.version,
      ).toBe(22);
    });
    await userEvent.keyboard('{Enter}');
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]).toMatchObject({
      expected_version: 22,
      intent: { kind: 'update_character', id: c.id, name: 'Renamed', sheet_json: null },
    });
  });
  it('assigns and clears owner with current id/version while keeping metadata fallback', async () => {
    const c = character({ owner: null });
    const f = await readyCharacters({
      characters: [c],
      node: <CharacterEditor characterId={c.id} />,
    });
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Owner' }), OTHER);
    expect(f.sent[0]).toMatchObject({
      expected_version: 4,
      intent: { kind: 'assign_character_owner', id: c.id, owner: OTHER },
    });
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Owner' }), '');
    expect(f.sent[1]?.intent).toEqual({ kind: 'assign_character_owner', id: c.id, owner: null });
    f.replaceRole('player');
    await waitFor(() => {
      expect(screen.queryByRole('combobox', { name: 'Owner' })).not.toBeInTheDocument();
    });
    expect(screen.getByText('Nobody')).toBeInTheDocument();
  });
  it('keeps metadata input on version updates but resets raw draft; changing character resets both', async () => {
    const c = character(),
      other = character({ id: 'other', name: 'Other', sheet_json: '{"other":1}' });
    const f = await readyCharacters({
      characters: [c, other],
      node: <CharacterEditor characterId={c.id} />,
    });
    fireEvent.doubleClick(screen.getByText('Aria'));
    const name = screen.getByRole('textbox', { name: 'Rename' });
    fireEvent.change(name, { target: { value: 'name draft' } });
    const raw = screen.getByRole('textbox', { name: 'Sheet (JSON)' });
    fireEvent.change(raw, { target: { value: '{"dirty":2}' } });
    f.replaceCharacters([{ ...c, version: 9, sheet_json: '{"remote":3}' }, other]);
    await waitFor(() => {
      expect(screen.getByRole('textbox', { name: 'Sheet (JSON)' })).toHaveValue('{"remote":3}');
    });
    expect(screen.getByRole('textbox', { name: 'Sheet (JSON)' })).not.toBe(raw);
    expect(name).toHaveValue('name draft');
    f.rerenderNode(<CharacterEditor characterId="other" />);
    expect(screen.queryByRole('textbox', { name: 'Rename' })).not.toBeInTheDocument();
    expect(screen.getByRole('textbox', { name: 'Sheet (JSON)' })).toHaveValue('{"other":1}');
    expect(f.sent).toHaveLength(0);
  });
});
