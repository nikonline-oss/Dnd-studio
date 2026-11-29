import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { crypt, id, setupBoard, boardSurface as surface } from './boardTestSetup';
import { queryKeys } from '@/shared/game/useGame';
import type { Snapshot } from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';
describe('Board command contracts', () => {
  it('keeps map-card rename validation, captured version and the full nullable request', async () => {
    const f = setupBoard('gm');
    const { canvas } = await surface();
    const card = within(canvas)
      .getByRole('button', { name: 'Sunken Crypt' })
      .closest('.board-card');
    if (!card) throw new Error('No card');
    fireEvent.contextMenu(card);
    await userEvent.click(screen.getByRole('menuitem', { name: 'Rename' }));
    const input = screen.getByRole('textbox', { name: 'Rename' });
    await userEvent.clear(input);
    await userEvent.type(input, '   ');
    const form = input.closest('form');
    if (!form) throw new Error('No form');
    fireEvent.submit(form);
    expect(f.sent).toHaveLength(0);
    expect(input).toBeInTheDocument();
    act(() => {
      f.replaceSnapshot({ ...f.snapshot, maps: [{ ...crypt, name: 'Fresh map', version: 9 }] });
    });
    await within(canvas).findByRole('button', { name: 'Fresh map' });
    await userEvent.clear(input);
    await userEvent.type(input, '  Draft  ');
    fireEvent.submit(form);
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]?.expected_version).toBe(1);
    expect(f.sent[0]?.intent).toEqual({
      kind: 'update_map',
      id: crypt.id,
      name: 'Draft',
      description: null,
      grid: null,
      visible_to_players: null,
    });
    expect(screen.queryByRole('textbox', { name: 'Rename' })).not.toBeInTheDocument();
  });
  it('updates edge direction and its label with null fields and the edge version', async () => {
    const { sent, client } = setupBoard('gm');
    await surface();
    act(() => {
      client.setQueryData<Snapshot>(
        queryKeys.snapshot,
        (current) =>
          current && {
            ...current,
            board_edges: [
              {
                id: id(60),
                board_id: id(1),
                from: id(2),
                to: id(3),
                label: 'Clue',
                directed: true,
                visibility: 'gm',
                version: 9,
              },
            ],
          },
      );
    });
    const label = await screen.findByText('Clue');
    await userEvent.click(label);
    await userEvent.click(screen.getByRole('checkbox', { name: 'Arrow' }));
    await waitFor(() => {
      expect(sent[0]).toMatchObject({
        expected_version: 9,
        intent: {
          kind: 'update_board_edge',
          id: id(60),
          label: null,
          directed: false,
          visibility: null,
        },
      });
    });
    fireEvent.contextMenu(label);
    await userEvent.click(screen.getByRole('menuitem', { name: 'Connection caption' }));
    const input = screen.getByRole('textbox', { name: 'Connection caption' });
    expect(input).toHaveFocus();
    await userEvent.clear(input);
    await userEvent.type(input, 'New clue{Enter}');
    await waitFor(() => {
      expect(sent[1]).toMatchObject({
        expected_version: 9,
        intent: {
          kind: 'update_board_edge',
          id: id(60),
          label: 'New clue',
          directed: null,
          visibility: null,
        },
      });
    });
  });

  it('confirms global map-card deletion using the latest node version', async () => {
    const { sent, client } = setupBoard('gm');
    const { canvas } = await surface();
    const card = within(canvas)
      .getByRole('button', { name: 'Sunken Crypt' })
      .closest('.board-card') as HTMLElement;
    fireEvent.contextMenu(card);
    await userEvent.click(screen.getByRole('menuitem', { name: /Delete map everywhere/ }));
    const dialog = screen.getByRole('alertdialog');
    expect(dialog).toHaveTextContent('Delete map everywhere');
    expect(sent).toEqual([]);
    act(() => {
      client.setQueryData<Snapshot>(
        queryKeys.snapshot,
        (current) =>
          current && {
            ...current,
            board_nodes: current.board_nodes.map((node) =>
              node.id === id(5) ? { ...node, version: 7, visibility: 'players' } : node,
            ),
          },
      );
    });
    await waitFor(() => {
      expect(card).toHaveAttribute('data-hidden', 'false');
    });
    await userEvent.click(within(dialog).getByRole('button', { name: 'Delete?' }));
    await waitFor(() => {
      expect(sent[0]).toMatchObject({
        expected_version: 7,
        intent: { kind: 'delete_board_node', id: id(5) },
      });
    });
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  });

  it.each([
    ['New map', ['create_map', 'create_board_node']],
    ['Import map…', ['create_board_node']],
  ] as const)(
    'keeps card selection when %s succeeds and opens the map after its card',
    async (button, kinds) => {
      const { sent } = setupBoard('gm');
      const { card } = await surface();
      await userEvent.click(card);
      await userEvent.click(screen.getByRole('button', { name: button }));
      await waitFor(() => {
        expect(sent.map(({ intent }) => intent.kind)).toEqual(kinds);
      });
      const last = sent.at(-1)?.intent;
      if (last?.kind !== 'create_board_node' || last.content.type !== 'link')
        throw new Error('map card missing');
      await waitFor(() => {
        expect(useSelection.getState().active).toMatchObject({
          kind: 'map',
          id: last.content.type === 'link' ? last.content.target.id : '',
        });
      });
      expect(card).toHaveAttribute('data-selected', 'true');
    },
  );
});
