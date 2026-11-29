import { crypt, id, plot, setupBoardList } from './boardTestSetup';
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { useSelection } from '@/shared/state/selection';

async function menu(kind: 'board' | 'map') {
  if (kind === 'map' && !screen.queryByRole('list', { name: 'Maps in Plot' }))
    await userEvent.click(await screen.findByRole('button', { name: 'Show maps in Plot' }));
  await userEvent.click(
    await screen.findByRole('button', {
      name: kind === 'board' ? 'Commands: Plot' : 'Commands: Sunken Crypt',
    }),
  );
}
describe('board navigator commands', () => {
  it.each(['board', 'map'] as const)(
    'keeps a captured %s version and draft across snapshot updates',
    async (kind) => {
      const f = setupBoardList();
      await menu(kind);
      await userEvent.click(
        screen.getByRole('menuitem', { name: kind === 'board' ? 'Rename board' : 'Rename' }),
      );
      const field = screen.getByRole('textbox');
      expect(field).toHaveFocus();
      expect(field).toHaveAttribute('maxlength', '200');
      await userEvent.clear(field);
      await userEvent.type(field, '  Draft  ');
      act(() => {
        f.replaceSnapshot({
          ...f.snapshot,
          boards: [{ ...plot, name: 'Fresh board', version: 9 }],
          maps: [{ ...crypt, name: 'Fresh map', version: 9 }],
        });
      });
      await screen.findByRole('button', { name: kind === 'board' ? 'Fresh board' : 'Fresh map' });
      expect(screen.getByRole('textbox')).toBe(field);
      expect(field).toHaveValue('  Draft  ');
      await userEvent.keyboard('{Enter}');
      await waitFor(() => {
        expect(f.sent).toHaveLength(1);
      });
      expect(f.sent[0]?.expected_version).toBe(1);
      expect(f.sent[0]?.intent).toEqual(
        kind === 'board'
          ? { kind: 'update_board', id: plot.id, name: 'Draft', visible_to_players: null }
          : {
              kind: 'update_map',
              id: crypt.id,
              name: 'Draft',
              visible_to_players: null,
              description: null,
              grid: null,
            },
      );
      expect(screen.queryByRole('textbox')).not.toBeInTheDocument();
    },
  );
  it.each(['board', 'map'] as const)(
    'skips empty/unchanged %s names, cancels Escape and commits blur once',
    async (kind) => {
      const f = setupBoardList();
      const rename = async () => {
        await menu(kind);
        await userEvent.click(
          screen.getByRole('menuitem', { name: kind === 'board' ? 'Rename board' : 'Rename' }),
        );
        return screen.getByRole('textbox');
      };
      let field = await rename();
      fireEvent.blur(field);
      expect(f.sent).toHaveLength(0);
      field = await rename();
      await userEvent.clear(field);
      await userEvent.type(field, '   {Enter}');
      expect(f.sent).toHaveLength(0);
      field = await rename();
      await userEvent.clear(field);
      await userEvent.type(field, 'Aborted{Escape}');
      expect(f.sent).toHaveLength(0);
      field = await rename();
      fireEvent.change(field, { target: { value: 'Changed' } });
      fireEvent.blur(field);
      await waitFor(() => {
        expect(f.sent).toHaveLength(1);
      });
    },
  );
  it.each(['board', 'map'] as const)(
    'keeps %s visibility booleans and captured version',
    async (kind) => {
      const f = setupBoardList();
      await menu(kind);
      await userEvent.click(
        screen.getByRole('menuitem', {
          name: kind === 'board' ? 'Hide from players' : 'Show to players',
        }),
      );
      await waitFor(() => {
        expect(f.sent).toHaveLength(1);
      });
      expect(f.sent[0]?.expected_version).toBe(1);
      expect(f.sent[0]?.intent).toEqual(
        kind === 'board'
          ? { kind: 'update_board', id: plot.id, name: null, visible_to_players: false }
          : {
              kind: 'update_map',
              id: crypt.id,
              name: null,
              visible_to_players: true,
              description: null,
              grid: null,
            },
      );
    },
  );
  it.each(['board', 'map'] as const)(
    'cancels %s deletion and closes confirmation before rejection',
    async (kind) => {
      const f = setupBoardList();
      let complete: (value: unknown) => void = () => {};
      f.respondWith(
        () =>
          new Promise((resolve) => {
            complete = resolve;
          }),
      );
      const remove = async () => {
        await menu(kind);
        await userEvent.click(
          screen.getByRole('menuitem', { name: kind === 'board' ? 'Delete board' : 'Delete' }),
        );
      };
      await remove();
      expect(f.sent).toHaveLength(0);
      await userEvent.click(
        within(screen.getByRole('alertdialog')).getByRole('button', { name: 'Cancel' }),
      );
      expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
      await remove();
      act(() => {
        f.replaceSnapshot({
          ...f.snapshot,
          boards: [{ ...plot, version: 9 }],
          maps: [{ ...crypt, version: 9 }],
        });
      });
      await act(async () => {
        await new Promise((resolve) => setTimeout(resolve, 0));
      });
      await userEvent.click(
        within(screen.getByRole('alertdialog')).getByRole('button', { name: 'Delete?' }),
      );
      expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
      await waitFor(() => {
        expect(f.sent).toHaveLength(1);
      });
      expect(f.sent[0]).toMatchObject({
        expected_version: 1,
        intent: {
          kind: kind === 'board' ? 'delete_board' : 'delete_map',
          id: kind === 'board' ? plot.id : crypt.id,
        },
      });
      act(() => {
        complete({ status: 'rejected', reason: { code: 'forbidden' } });
      });
      expect(await screen.findByRole('alert')).toBeInTheDocument();
    },
  );
  it.each(['accepted', 'rejected'] as const)(
    'opens the created id only after create is %s',
    async (status) => {
      const f = setupBoardList();
      let complete: (value: unknown) => void = () => {};
      f.respondWith(
        () =>
          new Promise((resolve) => {
            complete = resolve;
          }),
      );
      await screen.findByRole('button', { name: 'New board' });
      act(() => {
        f.replaceSnapshot({
          ...f.snapshot,
          boards: [plot, { ...plot, id: id(10), name: 'Other' }],
        });
      });
      await screen.findByRole('button', { name: 'Other' });
      await userEvent.click(screen.getByRole('button', { name: 'New board' }));
      await waitFor(() => {
        expect(f.sent).toHaveLength(1);
      });
      const intent = f.sent[0]?.intent;
      if (intent?.kind !== 'create_board') throw new Error('No create');
      expect(intent.name).toBe('Board 3');
      expect(f.sent[0]?.expected_version).toBeNull();
      expect(useSelection.getState().active).toBeNull();
      act(() => {
        complete(
          status === 'accepted'
            ? { status: 'accepted', seq: 2 }
            : { status: 'rejected', reason: { code: 'forbidden' } },
        );
      });
      if (status === 'accepted')
        await waitFor(() => {
          expect(useSelection.getState().active).toEqual({ kind: 'board', id: intent.id });
        });
      else {
        await screen.findByRole('alert');
        expect(useSelection.getState().active).toBeNull();
      }
    },
  );
  it('disables pending mutation menus while retaining double-click edit and commit behavior', async () => {
    const f = setupBoardList();
    const complete: ((value: unknown) => void)[] = [];
    f.respondWith(
      () =>
        new Promise((resolve) => {
          complete.push(resolve);
        }),
    );
    await menu('board');
    await userEvent.click(screen.getByRole('menuitem', { name: 'Hide from players' }));
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    await menu('board');
    expect(screen.getByRole('menuitem', { name: 'Rename board' })).toBeDisabled();
    expect(screen.getByRole('menuitem', { name: 'Delete board' })).toBeDisabled();
    expect(screen.getByRole('menuitem', { name: 'New board' })).toBeDisabled();
    expect(screen.getByRole('menuitem', { name: 'Open' })).toBeEnabled();
    await userEvent.keyboard('{Escape}');
    await userEvent.dblClick(screen.getByText('Plot', { selector: '.board-nav-name' }));
    await userEvent.clear(screen.getByRole('textbox'));
    await userEvent.type(screen.getByRole('textbox'), 'Pending rename{Enter}');
    await waitFor(() => {
      expect(f.sent).toHaveLength(2);
    });
    act(() => {
      complete.forEach((resolve) => {
        resolve({ status: 'accepted', seq: 2 });
      });
    });
  });
  it('keeps an inline draft when the role changes without adding a reset', async () => {
    const f = setupBoardList();
    await menu('board');
    await userEvent.click(screen.getByRole('menuitem', { name: 'Rename board' }));
    const field = screen.getByRole('textbox');
    await userEvent.clear(field);
    await userEvent.type(field, 'Draft');
    act(() => {
      f.replaceRole('player');
    });
    await waitFor(() => {
      expect(screen.queryByRole('button', { name: 'New board' })).not.toBeInTheDocument();
    });
    expect(screen.getByRole('textbox')).toBe(field);
    expect(field).toHaveValue('Draft');
    await userEvent.keyboard('{Escape}');
    expect(f.sent).toHaveLength(0);
  });
});
