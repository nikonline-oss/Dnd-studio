import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { character, ME, OTHER, readyCharacters } from './characterListTestSetup';
import { useSelection } from '@/shared/state/selection';
import { CHARACTER_DRAG_TYPE } from '@/shared/dragTypes';

afterEach(() => {
  useSelection.getState().reset();
});
describe('character navigator roles and rows', () => {
  it.each([
    [
      'gm',
      'draft',
      ME,
      [
        'Open character sheet',
        'Add PC',
        'Add NPC',
        'Archive',
        'Submit for approval',
        'Delete character',
      ],
    ],
    [
      'co_gm',
      'pending_approval',
      OTHER,
      [
        'Open character sheet',
        'Add PC',
        'Add NPC',
        'Approve',
        'Return for changes',
        'Archive',
        'Delete character',
      ],
    ],
    ['gm', 'archived', ME, ['Open character sheet', 'Add PC', 'Add NPC', 'Delete character']],
    ['player', 'draft', ME, ['Open character sheet', 'Add PC', 'Submit for approval']],
    ['player', 'draft', OTHER, ['Open character sheet', 'Add PC']],
    ['player', 'active', ME, ['Open character sheet', 'Add PC']],
    ['spectator', 'draft', ME, ['Open character sheet']],
  ] as const)('keeps menu ordering/rights for %s/%s', async (role, status, owner, expected) => {
    const f = await readyCharacters({ role, characters: [character({ status, owner })] });
    fireEvent.contextMenu(screen.getByText('Aria'));
    expect(screen.getAllByRole('menuitem').map((x) => x.textContent)).toEqual(expected);
    expect(f.sent).toHaveLength(0);
  });
  it.each(['gm', 'co_gm', 'player', 'spectator'] as const)(
    'keeps background and toolbar creation for %s',
    async (role) => {
      const f = await readyCharacters({ role, characters: [] });
      expect(screen.getByText('No characters yet')).toBeInTheDocument();
      expect(f.container.querySelector('.nav-count')).toBeNull();
      expect(screen.queryByRole('button', { name: 'Add PC' }) !== null).toBe(role !== 'spectator');
      expect(screen.queryByRole('button', { name: 'Add NPC' }) !== null).toBe(
        role === 'gm' || role === 'co_gm',
      );
      fireEvent.contextMenu(screen.getByRole('list', { name: 'Characters' }));
      expect(screen.queryAllByRole('menuitem').map((x) => x.textContent)).toEqual(
        role === 'spectator' ? [] : role === 'player' ? ['Add PC'] : ['Add PC', 'Add NPC'],
      );
      expect(f.sent).toHaveLength(0);
    },
  );
  it('selects the inspector on click/context and opens a center sheet only on menu choice', async () => {
    const f = await readyCharacters();
    const row = screen.getByText('Aria').closest('li');
    if (!row) throw Error('missing row');
    await userEvent.click(row);
    expect(row).toHaveAttribute('aria-current', 'true');
    expect(useSelection.getState().inspect).toBe('character');
    expect(useSelection.getState().tabs).toEqual([]);
    act(() => {
      useSelection.setState({ inspect: 'map' });
    });
    expect(row).toHaveAttribute('aria-current', 'false');
    fireEvent.contextMenu(row, { clientX: 20, clientY: 30 });
    expect(row).toHaveAttribute('aria-current', 'true');
    expect(screen.getByRole('menu')).toHaveStyle({ left: '20px', top: '30px' });
    await userEvent.click(screen.getByRole('menuitem', { name: 'Open character sheet' }));
    expect(useSelection.getState().active).toEqual({ kind: 'character', id: character().id });
    expect(f.sent).toHaveLength(0);
  });
  it('keeps background propagation and stops row context propagation', async () => {
    const f = await readyCharacters();
    const bubbled = vi.fn();
    document.addEventListener('contextmenu', bubbled);
    try {
      fireEvent.contextMenu(screen.getByText('Aria'));
      expect(bubbled).not.toHaveBeenCalled();
      fireEvent.contextMenu(f.container.firstElementChild as HTMLElement);
      expect(bubbled).toHaveBeenCalledTimes(1);
    } finally {
      document.removeEventListener('contextmenu', bubbled);
    }
  });
  it.each(['gm', 'co_gm', 'player', 'spectator'] as const)(
    'preserves draggable and HTML payload for %s',
    async (role) => {
      await readyCharacters({ role });
      const row = screen.getByText('Aria').closest('li');
      if (!row) throw Error('missing row');
      expect(row).toHaveAttribute('draggable', String(role === 'gm' || role === 'co_gm'));
      if (role === 'gm' || role === 'co_gm')
        expect(row).toHaveAttribute('title', 'Drag onto the map to place a token');
      else expect(row).not.toHaveAttribute('title');
      const dataTransfer = { setData: vi.fn(), effectAllowed: 'none' };
      fireEvent.dragStart(row, { dataTransfer });
      // A synthetic drag still runs the old handler on a nondraggable row; no new guard is added.
      expect(dataTransfer.setData).toHaveBeenCalledExactlyOnceWith(
        CHARACTER_DRAG_TYPE,
        character().id,
      );
      expect(dataTransfer.effectAllowed).toBe('copy');
    },
  );
  it('keeps avatar/name/status DOM and row identity after snapshot reorder', async () => {
    const first = character({ name: '  aria' });
    const hidden = character({ id: 'hidden', name: '', kind: 'npc', status: 'archived' });
    const f = await readyCharacters({ characters: [first, hidden] });
    const row = screen.getByText('aria', { exact: false }).closest('li');
    if (!row) throw Error('missing row');
    expect(row.querySelector('.avatar')).toHaveTextContent('A');
    expect(row.querySelector('.avatar')).toHaveAttribute('data-kind', 'pc');
    const second = screen.getByText('Unknown').closest('li');
    expect(second?.querySelector('.avatar')).toHaveTextContent('?');
    f.replaceCharacters([
      { ...hidden, version: 9 },
      { ...first, name: 'Updated', version: 10 },
    ]);
    await waitFor(() => {
      expect(screen.getByText('Updated').closest('li')).toBe(row);
    });
    expect(screen.getByText('Unknown').closest('li')).toBe(second);
    expect(within(row).getByText('Draft')).toHaveAttribute('data-status', 'draft');
  });
  it('keeps virtualization, keys and scroll position across snapshot replacement', async () => {
    const many = Array.from({ length: 120 }, (_, i) =>
      character({ id: String(i), name: 'Hero ' + String(i) }),
    );
    const f = await readyCharacters({ characters: many });
    const list = screen.getByRole('list', { name: 'Characters' });
    const scroll = list.parentElement;
    if (!scroll) throw Error('missing scroll box');
    expect(screen.queryByText('Hero 119')).not.toBeInTheDocument();
    fireEvent.scroll(scroll, { target: { scrollTop: 3000 } });
    expect(screen.getByText('Hero 119')).toBeInTheDocument();
    expect(screen.queryByText('Hero 0')).not.toBeInTheDocument();
    f.replaceCharacters(many.map((c) => ({ ...c, version: 12, name: c.name + ' updated' })));
    await waitFor(() => {
      expect(screen.getByText('Hero 119 updated')).toBeInTheDocument();
    });
    expect(screen.getByRole('list', { name: 'Characters' }).parentElement).toBe(scroll);
    expect(scroll.scrollTop).toBe(3000);
  });
});
