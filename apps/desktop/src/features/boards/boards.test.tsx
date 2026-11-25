import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { crypt, id, setup } from './boardTestSetup';
import { useSelection } from '@/shared/state/selection';

describe('BoardView', () => {
  it('does not create a card when map import is cancelled', async () => {
    const sent = setup('co_gm', true);
    await userEvent.click(await screen.findByRole('button', { name: 'Import map…' }));
    await waitFor(() => expect(screen.getByRole('button', { name: 'Import map…' })).toBeEnabled());
    expect(sent).toEqual([]);
  });

  it('imports a map image and places its opening card on the current board', async () => {
    const sent = setup('gm');
    await userEvent.click(await screen.findByRole('button', { name: 'Import map…' }));
    await waitFor(() => {
      expect(sent).toHaveLength(1);
      expect(sent[0]?.intent).toMatchObject({
        kind: 'create_board_node',
        board_id: id(1),
        content: { type: 'link', target: { kind: 'map', id: id(200) } },
      });
    });
    expect(useSelection.getState().active).toMatchObject({ kind: 'map', id: id(200) });
  });

  it('creates a map from the open board and places an opening card on that board', async () => {
    const sent = setup('gm');
    await userEvent.click(await screen.findByRole('button', { name: 'New map' }));
    await waitFor(() => {
      expect(sent).toHaveLength(2);
    });
    const createMap = sent.find(({ intent }) => intent.kind === 'create_map');
    const createNode = sent.find(({ intent }) => intent.kind === 'create_board_node');
    expect(createMap?.intent).toMatchObject({
      kind: 'create_map',
      name: 'New map 2',
      visible_to_players: false,
    });
    expect(createNode?.intent).toMatchObject({
      kind: 'create_board_node',
      board_id: id(1),
      content: {
        type: 'link',
        target: {
          kind: 'map',
          id: createMap?.intent.kind === 'create_map' ? createMap.intent.id : '',
        },
      },
    });
  });

  it('GM roles pick a link in the selection form and it becomes a card', async () => {
    const sent = setup('gm');
    await userEvent.click(await screen.findByRole('button', { name: 'Link' }));
    const dialog = screen.getByRole('dialog', { name: 'Link to…' });
    await userEvent.type(within(dialog).getByRole('searchbox'), 'crypt');
    await userEvent.dblClick(within(dialog).getByRole('option', { name: /Sunken Crypt/ }));
    await waitFor(() => {
      expect(sent[0]?.intent).toMatchObject({
        kind: 'create_board_node',
        board_id: id(1),
        content: { type: 'link', target: { kind: 'map', id: crypt.id } },
        visibility: 'gm',
      });
    });
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });

  it('GM roles open a card to players', async () => {
    const sent = setup('gm');
    await userEvent.click(await screen.findByText('Secret passage'));
    await userEvent.click(screen.getByRole('button', { name: 'GM only' }));
    await waitFor(() => {
      expect(sent[0]).toMatchObject({
        expected_version: 1,
        intent: { kind: 'update_board_node', id: id(3), visibility: 'players' },
      });
    });
  });

  it('GM roles resize a card by its corner', async () => {
    const sent = setup('gm');
    const card = (await screen.findByText('Secret passage')).closest('.board-card') as HTMLElement;
    const corner = card.querySelector('.board-card-resize') as HTMLElement;
    const canvas = screen.getByRole('application', { name: 'Board canvas' });
    fireEvent.pointerDown(corner, { button: 0, clientX: 200, clientY: 100 });
    fireEvent.pointerMove(canvas, { clientX: 300, clientY: 150 });
    fireEvent.pointerUp(canvas, { clientX: 300, clientY: 150 });
    await waitFor(() => {
      expect(sent[0]).toMatchObject({
        expected_version: 1,
        // 200×100 px + 100×50 px, in Units16.
        intent: { kind: 'update_board_node', id: id(3), width: 300 * 16, height: 150 * 16 },
      });
    });
  });

  it('triggers are blocks: placed with the selection form, run from the board, linked to what they open', async () => {
    const sent = setup('gm');
    const block = await screen.findByRole('group', { name: 'Trigger' });
    expect(block).toHaveTextContent('Collapse');
    expect(block).toHaveTextContent('Show to players');
    expect(document.querySelectorAll('.board-trigger-line')).toHaveLength(1);
    await userEvent.click(within(block).getByRole('button', { name: 'Run' }));
    await waitFor(() => {
      expect(sent[0]?.intent).toEqual({ kind: 'fire_trigger', id: id(50), token: null });
    });

    await userEvent.click(screen.getByRole('button', { name: 'Trigger' }));
    await userEvent.dblClick(screen.getByRole('option', { name: /Collapse/ }));
    await waitFor(() => {
      expect(sent[1]?.intent).toMatchObject({
        kind: 'create_board_node',
        content: { type: 'trigger', id: id(50) },
      });
    });
  });

  it('players only look', async () => {
    setup('player');
    expect(await screen.findByText('The missing mayor')).toBeInTheDocument();
    expect(screen.queryByRole('toolbar', { name: 'Board tools' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'New board' })).not.toBeInTheDocument();
  });
});

describe('BoardList', () => {
  it('shows maps nested under an expandable board and opens a selected map', async () => {
    setup('gm');
    await userEvent.click(await screen.findByRole('button', { name: 'Show maps in Plot' }));
    const maps = await screen.findByRole('list', { name: 'Maps in Plot' });
    await userEvent.click(within(maps).getByRole('button', { name: 'Sunken Crypt' }));
    expect(useSelection.getState().mapId).toBe(crypt.id);
    expect(useSelection.getState().center).toBe('map');
  });
});

describe('BoardList context commands', () => {
  it('offers creation on the empty navigator background', async () => {
    const sent = setup('gm');
    const list = await screen.findByRole('list', { name: 'Boards' });
    fireEvent.contextMenu(list);
    await userEvent.click(screen.getByRole('menuitem', { name: 'New board' }));
    await waitFor(() => {
      expect(sent[0]?.intent.kind).toBe('create_board');
    });
  });
  it('renames a board from its context menu', async () => {
    const sent = setup('gm');
    fireEvent.contextMenu(
      (await screen.findByText('Plot')).closest('.board-tree-group') as HTMLElement,
    );
    await userEvent.click(screen.getByRole('menuitem', { name: 'Rename board' }));
    const input = screen.getByRole('textbox', { name: 'Rename board' });
    await userEvent.clear(input);
    await userEvent.type(input, 'Clues{Enter}');
    await waitFor(() => {
      expect(sent[0]?.intent).toMatchObject({ kind: 'update_board', name: 'Clues' });
    });
  });
  it('keeps player menus read only', async () => {
    setup('player');
    fireEvent.contextMenu(
      (await screen.findByText('Plot')).closest('.board-tree-group') as HTMLElement,
    );
    expect(screen.getByRole('menu')).toBeInTheDocument();
    expect(screen.queryByRole('menuitem', { name: 'Delete board' })).not.toBeInTheDocument();
  });
  it('renames a nested map from its context menu', async () => {
    const sent = setup('gm');
    await userEvent.click(await screen.findByRole('button', { name: 'Show maps in Plot' }));
    fireEvent.contextMenu(
      within(screen.getByRole('list', { name: 'Maps in Plot' })).getByRole('button', {
        name: 'Sunken Crypt',
      }),
    );
    await userEvent.click(screen.getByRole('menuitem', { name: 'Rename' }));
    const input = screen.getByRole('textbox', { name: 'Rename' });
    await userEvent.clear(input);
    await userEvent.type(input, 'Crypt 2{Enter}');
    await waitFor(() => {
      expect(sent[0]?.intent).toMatchObject({ kind: 'update_map', id: crypt.id, name: 'Crypt 2' });
    });
  });
});

describe('Board canvas context commands', () => {
  it('creates notes through the background menu', async () => {
    const sent = setup('gm');
    fireEvent.contextMenu(await screen.findByRole('application', { name: 'Board canvas' }));
    await userEvent.click(screen.getByRole('menuitem', { name: 'Note' }));
    await waitFor(() => {
      expect(sent[0]?.intent).toMatchObject({
        kind: 'create_board_node',
        content: { type: 'note' },
      });
    });
  });
  it('edits a note through its card menu', async () => {
    setup('gm');
    fireEvent.contextMenu(
      (await screen.findByText('Secret passage')).closest('.board-card') as HTMLElement,
    );
    await userEvent.click(screen.getByRole('menuitem', { name: 'Edit note' }));
    expect(screen.getByRole('textbox', { name: 'Note text' })).toHaveValue('Secret passage');
  });
});

describe('Board map deletion', () => {
  it('requires confirmation before deleting a nested map globally', async () => {
    const sent = setup('gm');
    await userEvent.click(await screen.findByRole('button', { name: 'Show maps in Plot' }));
    fireEvent.contextMenu(
      within(screen.getByRole('list', { name: 'Maps in Plot' })).getByRole('button', {
        name: 'Sunken Crypt',
      }),
    );
    await userEvent.click(screen.getByRole('menuitem', { name: 'Delete' }));
    expect(sent).toEqual([]);
    const dialog = screen.getByRole('alertdialog');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Delete?' }));
    await waitFor(() => {
      expect(sent[0]).toMatchObject({
        expected_version: 1,
        intent: { kind: 'delete_map', id: crypt.id },
      });
    });
  });
});
