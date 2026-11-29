import { crypt, id, plot, setupBoardList } from './boardTestSetup';
import { act, fireEvent, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import type { BoardNodeDto } from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';

const link = (n: number, board: string, map: string): BoardNodeDto => ({
  id: id(n),
  board_id: board,
  content: { type: 'link', target: { kind: 'map', id: map } },
  x: 0,
  y: 0,
  width: 1600,
  height: 1600,
  visibility: 'gm',
  version: 1,
});
describe('board navigator groups', () => {
  it('keeps stable board sort, map order, duplicate/dangling links and shared membership', async () => {
    const boards = [
      { ...plot, id: id(10), name: 'Late', sort_order: 2 },
      plot,
      { ...plot, id: id(11), name: 'Tied' },
    ];
    const f = setupBoardList('gm', {
      boards,
      maps: [
        { ...crypt, id: id(21), name: 'B' },
        { ...crypt, name: 'A' },
        { ...crypt, id: id(22), name: 'Unused' },
      ],
      board_nodes: [
        link(30, plot.id, crypt.id),
        link(31, plot.id, crypt.id),
        link(32, plot.id, id(21)),
        link(33, plot.id, id(99)),
        link(34, id(11), id(21)),
        {
          ...link(35, plot.id, id(21)),
          content: { type: 'link', target: { kind: 'journal', id: id(22) } },
        },
      ],
    });
    await screen.findByRole('button', { name: 'Show maps in Plot' });
    const groups = [...f.container.querySelectorAll('.board-tree-group')];
    expect(
      groups.map((e) => e.querySelector('.board-nav-open')?.getAttribute('aria-label')),
    ).toEqual(['Plot', 'Tied', 'Late']);
    expect(groups.map((e) => e.querySelector('.board-nav-count')?.textContent)).toEqual([
      '2',
      '1',
      '0',
    ]);
    expect(boards.map((b) => b.name)).toEqual(['Late', 'Plot', 'Tied']);
    await userEvent.click(screen.getByRole('button', { name: 'Show maps in Plot' }));
    const list = screen.getByRole('list', { name: 'Maps in Plot' });
    expect(
      [...list.querySelectorAll('.board-nav-open')].map((e) => e.getAttribute('aria-label')),
    ).toEqual(['B', 'A']);
    expect(screen.queryByRole('button', { name: 'Unused' })).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Show maps in Tied' }));
    expect(screen.getAllByRole('button', { name: 'B' })).toHaveLength(2);
    await userEvent.click(screen.getByRole('button', { name: 'Show maps in Late' }));
    expect(screen.getByText('No maps on this board')).toBeInTheDocument();
  });
  it.each(['gm', 'co_gm', 'player', 'spectator'] as const)(
    'keeps the empty navigator and creation access for %s',
    async (role) => {
      setupBoardList(role, { boards: [], maps: [], board_nodes: [] });
      const gm = role === 'gm' || role === 'co_gm';
      expect(
        await screen.findByText(gm ? /No boards yet/ : /has not shown any board/),
      ).toBeInTheDocument();
      if (gm) expect(screen.getByRole('button', { name: 'New board' })).toBeInTheDocument();
      else expect(screen.queryByRole('button', { name: 'New board' })).not.toBeInTheDocument();
    },
  );
  it.each(['gm', 'co_gm', 'player', 'spectator'] as const)(
    'keeps %s row/more/background menus and propagation',
    async (role) => {
      const f = setupBoardList(role);
      const gm = role === 'gm' || role === 'co_gm';
      if (gm) await screen.findByRole('button', { name: 'New board' });
      const more = await screen.findByRole('button', { name: 'Commands: Plot' });
      await userEvent.click(more);
      expect(screen.getAllByRole('menuitem').map((e) => e.textContent)).toEqual(
        gm
          ? [
              'Open',
              'Show maps in Plot',
              'Rename board',
              'Hide from players',
              'Delete board',
              'New board',
            ]
          : ['Open', 'Show maps in Plot'],
      );
      expect(useSelection.getState().active).toBeNull();
      await userEvent.keyboard('{Escape}');
      const row = f.container.querySelector('.board-tree-group');
      if (!row) throw new Error('No row');
      fireEvent.contextMenu(row, { clientX: 50, clientY: 70 });
      expect(screen.getByRole('menu')).toHaveStyle({ left: '50px', top: '70px' });
      expect(screen.getByRole('menuitem', { name: 'Open' })).toBeInTheDocument();
      await userEvent.keyboard('{Escape}');
      fireEvent.contextMenu(screen.getByRole('list', { name: 'Boards' }));
      if (gm)
        expect(screen.getAllByRole('menuitem').map((e) => e.textContent)).toEqual(['New board']);
      else expect(screen.queryByRole('menu')).not.toBeInTheDocument();
    },
  );
  it('keeps expansion across snapshots and highlights the active board/map', async () => {
    const f = setupBoardList();
    await userEvent.click(await screen.findByRole('button', { name: 'Show maps in Plot' }));
    await userEvent.click(screen.getByRole('button', { name: 'Sunken Crypt' }));
    expect(useSelection.getState().active).toEqual({ kind: 'map', id: crypt.id });
    expect(f.container.querySelector('.board-nav-map')).toHaveAttribute('aria-current', 'true');
    act(() => {
      f.replaceSnapshot({ ...f.snapshot, maps: [{ ...crypt, name: 'Fresh map', version: 9 }] });
    });
    await screen.findByRole('button', { name: 'Fresh map' });
    expect(screen.getByRole('list', { name: 'Maps in Plot' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Plot' }));
    expect(useSelection.getState().active).toEqual({ kind: 'board', id: plot.id });
    expect(f.container.querySelector('.board-tree-group > .board-nav-row')).toHaveAttribute(
      'aria-current',
      'true',
    );
    await userEvent.click(screen.getByRole('button', { name: 'Hide maps in Plot' }));
    await waitFor(() => {
      expect(screen.queryByRole('list', { name: 'Maps in Plot' })).not.toBeInTheDocument();
    });
  });
});
