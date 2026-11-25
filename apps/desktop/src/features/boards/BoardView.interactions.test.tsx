import { act, fireEvent, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { id, setupBoard, boardSurface as surface } from './boardTestSetup';
import { queryKeys } from '@/shared/game/useGame';
import type { Snapshot } from '@/shared/ipc/client';

describe('Board gesture and edit contracts', () => {
  it('keeps players read only when they drag a visible card', async () => {
    const { sent } = setupBoard('player');
    const { card, canvas } = await surface();
    fireEvent.pointerDown(card, { button: 0, clientX: 0, clientY: 0 });
    fireEvent.pointerMove(canvas, { clientX: 40, clientY: 20 });
    fireEvent.pointerUp(canvas);
    expect(sent).toEqual([]);
    expect(card.style.left).toBe('0px');
    expect(card.querySelector('.board-card-resize')).toBeNull();
    expect(screen.queryByRole('toolbar', { name: 'Card' })).not.toBeInTheDocument();
  });

  it('treats movement below four pixels as a click and commits at the threshold', async () => {
    const { sent } = setupBoard('gm');
    const { card, canvas } = await surface();
    fireEvent.pointerDown(card, { button: 0, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(canvas, { clientX: 13, clientY: 10 });
    fireEvent.pointerUp(canvas);
    expect(sent).toEqual([]);
    expect(card).toHaveAttribute('data-selected', 'true');
    fireEvent.pointerDown(card, { button: 0, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(canvas, { clientX: 14, clientY: 10 });
    fireEvent.pointerUp(canvas);
    await waitFor(() => {
      expect(sent).toHaveLength(1);
    });
    expect(sent[0]).toMatchObject({
      expected_version: null,
      intent: { kind: 'move_board_node', id: id(3), x: 64, y: 0 },
    });
  });

  it('converts drag and resize at zoom two to Units16 with unchanged versions and null fields', async () => {
    const { sent } = setupBoard('co_gm');
    const { card, canvas } = await surface();
    fireEvent.wheel(canvas, { deltaY: -Math.log(2) / 0.0015, clientX: 0, clientY: 0 });
    fireEvent.pointerDown(card, { button: 0, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(canvas, { clientX: 30, clientY: 20 });
    fireEvent.pointerUp(canvas);
    await waitFor(() => {
      expect(sent).toHaveLength(1);
    });
    expect(sent[0]?.intent).toEqual({ kind: 'move_board_node', id: id(3), x: 160, y: 80 });
    const corner = card.querySelector('.board-card-resize') as HTMLElement;
    fireEvent.pointerDown(corner, { button: 0, clientX: 200, clientY: 100 });
    fireEvent.pointerMove(canvas, { clientX: 220, clientY: 110 });
    fireEvent.pointerUp(canvas);
    await waitFor(() => {
      expect(sent).toHaveLength(2);
    });
    expect(sent[1]).toMatchObject({
      expected_version: 1,
      intent: {
        kind: 'update_board_node',
        id: id(3),
        content: null,
        width: 3360,
        height: 1680,
        visibility: null,
      },
    });
  });

  it('drops the local position after its authoritative echo so later remote movement is shown', async () => {
    const { client, sent } = setupBoard('gm');
    const { card, canvas } = await surface();
    fireEvent.pointerDown(card, { button: 0, clientX: 0, clientY: 0 });
    fireEvent.pointerMove(canvas, { clientX: 10, clientY: 0 });
    fireEvent.pointerUp(canvas);
    await waitFor(() => {
      expect(sent).toHaveLength(1);
    });
    expect(card.style.left).toBe('10px');
    const position = (x: number) => {
      client.setQueryData<Snapshot>(
        queryKeys.snapshot,
        (current) =>
          current && {
            ...current,
            board_nodes: current.board_nodes.map((node) =>
              node.id === id(3) ? { ...node, x } : node,
            ),
          },
      );
    };
    act(() => {
      position(160);
    });
    await waitFor(() => {
      expect(card.style.left).toBe('10px');
    });
    // Let the observer and the local-position acknowledgement effect finish.
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
    act(() => {
      position(320);
    });
    await waitFor(() => {
      expect(card.style.left).toBe('20px');
    });
  });

  it('keeps an unacknowledged drop for three seconds then returns to the snapshot', async () => {
    setupBoard('gm');
    const { card, canvas } = await surface();
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    try {
      fireEvent.pointerDown(card, { button: 0, clientX: 0, clientY: 0 });
      fireEvent.pointerMove(canvas, { clientX: 10, clientY: 0 });
      fireEvent.pointerUp(canvas);
      expect(card.style.left).toBe('10px');
      await act(async () => {
        await vi.advanceTimersByTimeAsync(2999);
      });
      expect(card.style.left).toBe('10px');
      await act(async () => {
        await vi.advanceTimersByTimeAsync(1);
      });
      expect(card.style.left).toBe('0px');
    } finally {
      vi.clearAllTimers();
      vi.useRealTimers();
    }
  });

  it('preserves note focus, save payload and Escape without a second edit', async () => {
    const { sent } = setupBoard('gm');
    const { card } = await surface();
    await userEvent.dblClick(card);
    let editor = await screen.findByRole('textbox', { name: 'Note text' });
    expect(editor).toHaveFocus();
    await userEvent.clear(editor);
    await userEvent.type(editor, 'Updated note');
    fireEvent.keyDown(editor, { key: 'Enter', ctrlKey: true });
    await waitFor(() => {
      expect(sent).toHaveLength(1);
    });
    expect(sent[0]).toMatchObject({
      expected_version: 1,
      intent: {
        kind: 'update_board_node',
        id: id(3),
        content: { type: 'note', markdown: 'Updated note' },
        width: null,
        height: null,
        visibility: null,
      },
    });
    await userEvent.dblClick(card);
    editor = await screen.findByRole('textbox', { name: 'Note text' });
    await userEvent.clear(editor);
    await userEvent.type(editor, 'Discarded');
    fireEvent.keyDown(editor, { key: 'Escape' });
    await waitFor(() =>
      expect(screen.queryByRole('textbox', { name: 'Note text' })).not.toBeInTheDocument(),
    );
    expect(sent).toHaveLength(1);
  });
});
