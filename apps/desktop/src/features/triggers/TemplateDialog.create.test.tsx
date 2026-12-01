import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { accepted, deferred, setupTemplate, template } from './templateTestSetup';
import type { IntentOutcome } from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';
import * as ids from '@/shared/ipc/uuid';
afterEach(() => {
  useSelection.getState().reset();
  vi.restoreAllMocks();
});
async function fill() {
  await userEvent.click(screen.getByRole('option'));
  fireEvent.change(screen.getByRole('textbox', { name: 'Value' }), { target: { value: 'Chosen' } });
}

describe('template creation sequence', () => {
  it('generates lazy UUIDs, sends two exact captured requests, opens trigger then closes', async () => {
    const first = deferred<IntentOutcome>(),
      second = deferred<IntentOutcome>();
    const uuid = vi.spyOn(ids, 'uuidv7');
    const f = await setupTemplate({
      props: { position: { x: 12, y: 34 } },
      respond: (e) => (e.intent.kind === 'create_trigger' ? first.promise : second.promise),
    });
    await fill();
    expect(uuid).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole('button', { name: 'Create trigger' }));
    expect(f.sent).toHaveLength(1);
    expect(uuid).toHaveBeenCalledTimes(2);
    const request = f.sent[0];
    if (request?.intent.kind !== 'create_trigger') throw Error('missing trigger');
    const triggerId = request.intent.id;
    expect(request).toMatchObject({
      expected_version: null,
      intent: {
        definition: {
          name: 'Chosen',
          map_ids: [],
          steps: [{ when: null, action: { type: 'chat', text: 'Chosen', gm_only: true } }],
        },
      },
    });
    const changedClose = vi.fn();
    f.changeProps({ boardId: 'other', position: { x: 99, y: 88 }, onClose: changedClose });
    await act(async () => {
      first.resolve(accepted);
      await first.promise;
    });
    await waitFor(() => {
      expect(f.sent).toHaveLength(2);
    });
    expect(uuid).toHaveBeenCalledTimes(4);
    expect(f.sent[1]).toMatchObject({
      expected_version: null,
      intent: {
        kind: 'create_board_node',
        board_id: 'board',
        content: { type: 'trigger', id: triggerId },
        x: 12,
        y: 34,
        width: 4160,
        height: 2400,
        visibility: 'gm',
      },
    });
    expect(useSelection.getState().active).toBeNull();
    await act(async () => {
      second.resolve(accepted);
      await second.promise;
    });
    await waitFor(() => {
      expect(f.onClose).toHaveBeenCalledOnce();
    });
    expect(changedClose).not.toHaveBeenCalled();
    expect(useSelection.getState().active).toEqual({ kind: 'trigger', id: triggerId });
  });
  it.each(['create_trigger', 'create_board_node'] as const)(
    'retains the filled form on %s rejection without rollback',
    async (kind) => {
      const f = await setupTemplate({
        respond: (e) =>
          e.intent.kind === kind ? { status: 'rejected', reason: { code: 'forbidden' } } : accepted,
      });
      await fill();
      await userEvent.click(screen.getByRole('button', { name: 'Create trigger' }));
      expect(await screen.findByRole('alert')).toHaveTextContent('You are not allowed');
      expect(f.sent).toHaveLength(kind === 'create_trigger' ? 1 : 2);
      expect(screen.getByRole('textbox', { name: 'Value' })).toHaveValue('Chosen');
      expect(f.onClose).not.toHaveBeenCalled();
      expect(useSelection.getState().active).toBeNull();
    },
  );
  it('keeps cancel/fields/selection active while pending and completes the old closure after unmount', async () => {
    const gate = deferred<IntentOutcome>();
    const f = await setupTemplate({
      respond: (e) => (e.intent.kind === 'create_trigger' ? gate.promise : accepted),
    });
    await fill();
    await userEvent.click(screen.getByRole('button', { name: 'Create trigger' }));
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Create trigger' })).toBeDisabled();
    });
    expect(screen.getByRole('textbox', { name: 'Value' })).toBeEnabled();
    fireEvent.change(screen.getByRole('textbox', { name: 'Value' }), {
      target: { value: 'Later' },
    });
    await userEvent.click(screen.getByRole('option'));
    expect(screen.getByRole('textbox', { name: 'Value' })).toHaveValue('');
    await userEvent.click(
      within(screen.getByRole('dialog')).getByText('Cancel', { selector: 'button' }),
    );
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    await act(async () => {
      gate.resolve(accepted);
      await gate.promise;
    });
    await waitFor(() => {
      expect(f.sent).toHaveLength(2);
      expect(f.onClose).toHaveBeenCalledTimes(2);
    });
    expect(f.sent[0]?.intent).toMatchObject({ definition: { name: 'Chosen' } });
  });
  it('keeps explicit map_ids and no-param completion/default position', async () => {
    const t = template({ params: [] });
    const definition = {
      name: 'Ready',
      map_ids: ['map'],
      enabled: true,
      once: false,
      event: { type: 'manual' },
      tokens: [],
      condition: null,
      steps: [],
    };
    const f = await setupTemplate({ templates: [{ ...t, definition }] });
    expect(screen.getByRole('button', { name: 'Create trigger' })).toBeDisabled();
    await userEvent.click(screen.getByRole('option'));
    expect(screen.queryByRole('status')).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Create trigger' }));
    await waitFor(() => {
      expect(f.sent).toHaveLength(2);
    });
    expect(f.sent[0]?.intent).toMatchObject({ definition: { map_ids: ['map'] } });
    expect(f.sent[1]?.intent).toMatchObject({ x: 0, y: 0 });
  });
});
