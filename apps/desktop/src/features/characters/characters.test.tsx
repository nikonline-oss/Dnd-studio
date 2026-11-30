import { fireEvent, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { CharacterEditor, sheetProblem } from './CharacterEditor';
import { CharacterList } from './CharacterList';
import { character, ME, OTHER, setupCharacters } from './characterListTestSetup';
import type { CharacterDto, Role } from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';

vi.mock('@/shared/ui/CodeEditor', async () => ({
  CodeEditor: (await import('./characterTestCodeEditor')).TestCharacterCodeEditor,
}));

function renderWith(role: Role, characters: CharacterDto[], node: React.ReactNode) {
  return setupCharacters({ role, characters, node }).sent;
}

afterEach(() => {
  useSelection.setState({ characterId: null, mapId: null, inspect: 'map' });
});

describe('sheetProblem', () => {
  it('mirrors the core rules (ADR-0016)', () => {
    expect(sheetProblem('{"hp": 3, "tags": ["a", 1]}')).toBeNull();
    expect(sheetProblem('{')).toBe('syntax');
    expect(sheetProblem('[1]')).toBe('not_object');
    expect(sheetProblem('{"w": 0.5}')).toBe('fraction');
    expect(sheetProblem('{"big": 9007199254740992}')).toBe('fraction');
  });
});

describe('CharacterList', () => {
  it('GM can add PCs and NPCs; NPCs have no owner', async () => {
    const sent = renderWith('gm', [], <CharacterList />);
    await userEvent.click(await screen.findByRole('button', { name: 'Add NPC' }));
    // Creating is a form now: the name is chosen before the intent is sent.
    await userEvent.click(await screen.findByRole('button', { name: 'Create' }));
    await waitFor(() => {
      expect(sent).toHaveLength(1);
    });
    expect(sent[0]?.intent).toMatchObject({
      kind: 'create_character',
      character_kind: 'npc',
      owner: null,
    });
  });

  it('players add only their own PC', async () => {
    const sent = renderWith('player', [], <CharacterList />);
    await userEvent.click(await screen.findByRole('button', { name: 'Add PC' }));
    expect(screen.queryByRole('button', { name: 'Add NPC' })).not.toBeInTheDocument();
    await userEvent.click(await screen.findByRole('button', { name: 'Create' }));
    await waitFor(() => {
      expect(sent).toHaveLength(1);
    });
    expect(sent[0]?.intent).toMatchObject({ character_kind: 'pc', owner: ME });
  });
});

describe('CharacterEditor', () => {
  it('owner edits the draft sheet and submits it with the current version', async () => {
    useSelection.setState({ characterId: character({}).id, inspect: 'character' });
    const sent = renderWith('player', [character({})], <CharacterEditor />);
    const sheet = await screen.findByLabelText('Sheet (JSON)');
    await userEvent.clear(sheet);
    await userEvent.type(sheet, '{{"hp": 0.5}');
    expect(screen.getByRole('alert')).toHaveTextContent('Numbers must be whole');
    expect(screen.getByRole('button', { name: 'Save sheet' })).toBeDisabled();

    await userEvent.click(screen.getByRole('button', { name: 'Submit for approval' }));
    await waitFor(() => {
      expect(sent).toHaveLength(1);
    });
    expect(sent[0]).toMatchObject({
      expected_version: 4,
      intent: { kind: 'submit_character' },
    });
    expect(screen.queryByRole('button', { name: 'Approve' })).not.toBeInTheDocument();
  });

  it('GM reviews a pending character', async () => {
    useSelection.setState({ characterId: character({}).id, inspect: 'character' });
    renderWith(
      'gm',
      [character({ status: 'pending_approval', owner: OTHER })],
      <CharacterEditor />,
    );
    expect(await screen.findByRole('button', { name: 'Approve' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Return for changes' })).toBeInTheDocument();
    expect(screen.getByRole('combobox', { name: 'Owner' })).toHaveValue(OTHER);
  });

  it('a player cannot edit someone else’s character', async () => {
    useSelection.setState({ characterId: character({}).id, inspect: 'character' });
    renderWith('player', [character({ owner: OTHER, status: 'active' })], <CharacterEditor />);
    await screen.findByText('Bob');
    expect(screen.queryByRole('button', { name: 'Save sheet' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Archive' })).not.toBeInTheDocument();
  });
});

describe('character context menus', () => {
  it('requires explicit confirmation before deleting a character with its version', async () => {
    const sent = renderWith('gm', [character({})], <CharacterList />);
    fireEvent.contextMenu(await screen.findByText('Aria'));
    await userEvent.click(
      screen.getByRole('menuitem', { name: /Delete character|characters.delete/ }),
    );
    expect(sent).toHaveLength(0);
    expect(screen.getByRole('dialog')).toBeInTheDocument();
    await userEvent.click(
      screen.getByRole('button', { name: /Delete character|characters.delete/ }),
    );
    await waitFor(() => {
      expect(sent).toHaveLength(1);
    });
    expect(sent[0]).toMatchObject({
      intent: { kind: 'delete_character', id: character({}).id },
      expected_version: 4,
    });
  });
  it('shows creation commands on the background, and hides deletion from players', async () => {
    renderWith('player', [character({})], <CharacterList />);
    const name = await screen.findByText('Aria');
    fireEvent.contextMenu(name);
    expect(
      screen.queryByRole('menuitem', { name: /Delete character|characters.delete/ }),
    ).not.toBeInTheDocument();
    await userEvent.keyboard('{Escape}');
    fireEvent.contextMenu(screen.getByRole('list', { name: 'Characters' }));
    expect(screen.getByRole('menuitem', { name: 'Add PC' })).toBeInTheDocument();
    expect(screen.queryByRole('menuitem', { name: 'Add NPC' })).not.toBeInTheDocument();
  });
});
