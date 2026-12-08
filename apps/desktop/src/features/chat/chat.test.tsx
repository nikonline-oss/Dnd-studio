import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { parseChatInput } from './ChatPanel';
import { ME, rollMessage, systemMessage, renderChat } from './chatTestSetup';
import type { ChatMessageDto } from '@/shared/ipc/client';
describe('parseChatInput', () => {
  it.each([
    [' /r\t d% ', { kind: 'roll', expression: 'd%', hidden: false }],
    ['/GR 1d6\n+ 2', { kind: 'roll', expression: '1d6\n+ 2', hidden: true }],
    ['/roll', { kind: 'empty' }],
    ['/gmroll   ', { kind: 'empty' }],
    [' \n ', { kind: 'empty' }],
    ['/r1d20', { kind: 'text', body: '/r1d20' }],
    ['/roller 1d6', { kind: 'text', body: '/roller 1d6' }],
    [' hello\nthere ', { kind: 'text', body: 'hello\nthere' }],
  ])('preserves whitespace and command boundaries for %s', (input, expected) => {
    expect(parseChatInput(input)).toEqual(expected);
  });
  it('recognizes roll commands and plain text', () => {
    expect(parseChatInput('  hi  ')).toEqual({ kind: 'text', body: 'hi' });
    expect(parseChatInput('/r 1d20+5')).toEqual({
      kind: 'roll',
      expression: '1d20+5',
      hidden: false,
    });
    expect(parseChatInput('/ROLL 4d6kh3')).toEqual({
      kind: 'roll',
      expression: '4d6kh3',
      hidden: false,
    });
    expect(parseChatInput('/gr 1d20 adv')).toEqual({
      kind: 'roll',
      expression: '1d20 adv',
      hidden: true,
    });
    expect(parseChatInput('/gmroll d%')).toEqual({ kind: 'roll', expression: 'd%', hidden: true });
    expect(parseChatInput('/r   ')).toEqual({ kind: 'empty' });
    expect(parseChatInput('/rolling stones')).toEqual({ kind: 'text', body: '/rolling stones' });
    expect(parseChatInput('')).toEqual({ kind: 'empty' });
  });
});

describe('ChatPanel', () => {
  it.each(['gm', 'co_gm'] as const)('lets %s open a manual roll request', async (role) => {
    renderChat(role, []);
    await userEvent.click(await screen.findByRole('button', { name: 'Request rolls' }));
    expect(screen.getByRole('dialog', { name: 'Request rolls' })).toBeInTheDocument();
    expect(
      screen.getByText('No active characters. Create or approve a character first.'),
    ).toBeInTheDocument();
  });
  it.each(['player', 'spectator'] as const)(
    'hides manual request creation from %s',
    async (role) => {
      renderChat(role, []);
      await screen.findByRole('textbox', { name: 'Message' });
      expect(screen.queryByRole('button', { name: 'Request rolls' })).not.toBeInTheDocument();
    },
  );
  it('renders a collected check summary including cancelled answers', async () => {
    renderChat('gm', [
      {
        ...systemMessage,
        visibility: 'gm',
        system: {
          code: 'rolls_collected',
          label: 'Notice',
          results: [
            { character: 'a', name: 'Aria', total: 18 },
            { character: 'b', name: 'Borin', total: null },
          ],
        },
      },
    ]);
    expect(await screen.findByText(/Notice.*Aria: 18.*Borin: cancelled/i)).toBeInTheDocument();
  });
  it('opens statistics and returns to the chat without losing a draft', async () => {
    renderChat('player', []);
    const input = await screen.findByRole('textbox', { name: 'Message' });
    await userEvent.type(input, 'Keep this draft');
    await userEvent.click(screen.getByRole('button', { name: 'Statistics' }));
    expect(await screen.findByText('No visible rolls yet.')).toBeInTheDocument();
    expect(screen.queryByRole('textbox', { name: 'Message' })).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'All' }));
    expect(screen.getByRole('textbox', { name: 'Message' })).toHaveValue('Keep this draft');
  });
  it('switches between all messages and the personal feed without losing the shared chat', async () => {
    const own = {
      ...systemMessage,
      kind: 'text' as const,
      system: null,
      sender: ME,
      body: 'My message',
    };
    const other = {
      ...own,
      id: 'other-message',
      sender: 'someone-else',
      body: 'Unrelated message',
    };
    renderChat('player', [own, other]);
    await userEvent.click(await screen.findByRole('button', { name: 'Mine' }));
    expect(screen.getByText('My message')).toBeInTheDocument();
    expect(screen.queryByText('Unrelated message')).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'All' }));
    expect(screen.getByText('Unrelated message')).toBeInTheDocument();
  });
  it('pages with the unfiltered cursor even when a whole page contains no personal messages', async () => {
    const latest = {
      ...systemMessage,
      kind: 'text' as const,
      system: null,
      sender: 'other',
      body: 'Unrelated latest',
    };
    const page = Array.from({ length: 50 }, (_, i) => ({
      ...latest,
      id: `0190a000-0000-7000-8000-${String(i + 100).padStart(12, '0')}`,
      body: `Older unrelated ${i}`,
    }));
    const cursors: (string | null)[] = [];
    renderChat('player', [latest], (before) => {
      cursors.push(before);
      return Promise.resolve(
        cursors.length === 1
          ? page
          : [{ ...latest, id: 'old-mine', sender: ME, body: 'Older personal message' }],
      );
    });
    await userEvent.click(await screen.findByRole('button', { name: 'Mine' }));
    await userEvent.click(screen.getByRole('button', { name: 'Load earlier messages' }));
    await waitFor(() => {
      expect(cursors).toHaveLength(1);
    });
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Load earlier messages' })).toBeEnabled();
    });
    await userEvent.click(screen.getByRole('button', { name: 'Load earlier messages' }));
    expect(await screen.findByText('Older personal message')).toBeInTheDocument();
    expect(cursors).toEqual([latest.id, page[0]?.id]);
  });
  it('finds a linked character event after that character has been renamed', async () => {
    const message = {
      ...systemMessage,
      related_characters: ['hero'],
      system: { code: 'resource_changed' as const, name: 'Old name', resource: 'hp', delta: -2 },
    };
    renderChat('player', [message], () => Promise.resolve([]), [
      {
        id: 'hero',
        kind: 'pc',
        name: 'New name',
        owner: ME,
        status: 'active',
        sheet_json: '{}',
        version: 2,
      },
    ]);
    await userEvent.click(await screen.findByRole('button', { name: 'Mine' }));
    expect(screen.getByText(/Old name/)).toBeInTheDocument();
  });
  it('can request visible history even when the snapshot chat is empty', async () => {
    const calls: unknown[] = [];
    renderChat('player', [], (before, limit) => {
      calls.push({ before, limit });
      return Promise.resolve([
        { ...systemMessage, kind: 'text', system: null, body: 'Before hidden rolls' },
      ]);
    });
    await userEvent.click(await screen.findByRole('button', { name: 'Load earlier messages' }));
    expect(await screen.findByText('Before hidden rolls')).toBeInTheDocument();
    expect(calls).toEqual([{ before: null, limit: 50 }]);
  });

  it('loads one history page at a time and merges overlapping snapshot messages', async () => {
    const recent: ChatMessageDto = {
      ...systemMessage,
      kind: 'text',
      body: 'Snapshot message',
      system: null,
    };
    const older: ChatMessageDto = { ...recent, id: ME, body: 'Older message' };
    let release: (page: ChatMessageDto[]) => void = () => {};
    const response = new Promise<ChatMessageDto[]>((resolve) => {
      release = resolve;
    });
    const calls: unknown[] = [];
    renderChat('player', [recent], (before, limit) => {
      calls.push({ before, limit });
      return response;
    });
    const button = await screen.findByRole('button', { name: 'Load earlier messages' });
    await userEvent.click(button);
    expect(button).toBeDisabled();
    expect(calls).toEqual([{ before: recent.id, limit: 50 }]);
    release([older, recent]);
    expect(await screen.findByText('Older message')).toBeInTheDocument();
    expect(screen.getAllByText('Snapshot message')).toHaveLength(1);
    expect(screen.queryByRole('button', { name: 'Load earlier messages' })).not.toBeInTheDocument();
  });

  it('reports a history failure and lets the user retry', async () => {
    const recent: ChatMessageDto = {
      ...systemMessage,
      kind: 'text',
      body: 'Latest',
      system: null,
    };
    let attempts = 0;
    renderChat('player', [recent], () => {
      if (++attempts === 1) return Promise.reject(new Error('network lost'));
      return Promise.resolve([{ ...recent, id: ME, body: 'Recovered older message' }]);
    });
    await userEvent.click(await screen.findByRole('button', { name: 'Load earlier messages' }));
    expect(await screen.findByRole('alert')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Load earlier messages' }));
    expect(await screen.findByText('Recovered older message')).toBeInTheDocument();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    expect(attempts).toBe(2);
  });

  it('shows what triggers did (ADR-0024)', async () => {
    const system = (id: string, message: ChatMessageDto['system']): ChatMessageDto => ({
      ...systemMessage,
      id,
      system: message,
    });
    renderChat('gm', [
      system('0190a000-0000-7000-8000-0000000000b1', {
        code: 'narration',
        text: 'The floor creaks.',
      }),
      system('0190a000-0000-7000-8000-0000000000b2', {
        code: 'resource_changed',
        name: 'Aria',
        resource: 'hp',
        delta: -4,
      }),
      system('0190a000-0000-7000-8000-0000000000b3', {
        code: 'condition_changed',
        name: 'Aria',
        condition: 'poisoned',
        added: true,
      }),
      system('0190a000-0000-7000-8000-0000000000b4', {
        code: 'item_given',
        name: 'Aria',
        item: 'Old key',
      }),
    ]);
    expect(await screen.findByText('The floor creaks.')).toBeInTheDocument();
    // Without a system the ids stand in for the names.
    expect(screen.getByText('Aria loses 4 (hp)')).toBeInTheDocument();
    expect(screen.getByText('Aria is now poisoned')).toBeInTheDocument();
    expect(screen.getByText('Aria receives Old key')).toBeInTheDocument();
  });

  it('shows rolls with every die (dropped ones marked), hidden badge and system messages', async () => {
    renderChat('gm', [rollMessage, systemMessage]);
    expect(await screen.findByText('Aria was approved')).toBeInTheDocument();
    expect(screen.getByText('hidden')).toBeInTheDocument();
    expect(screen.getByLabelText('Total')).toHaveTextContent('20');
    expect(screen.getByText('4')).toHaveAttribute('data-kept', 'false');
    // The stored name is shown even though the sender was deleted (sender = null).
    expect(screen.getByText('Aria', { selector: 'strong' })).toBeInTheDocument();
  });

  it('sends text and rolls', async () => {
    const sent = renderChat('player');
    const input = await screen.findByLabelText('Message');
    await userEvent.type(input, 'Hello{Enter}');
    await userEvent.type(input, '/r 2d6+1{Enter}');
    await waitFor(() => {
      expect(sent).toHaveLength(2);
    });
    expect(sent[0]?.intent).toMatchObject({ kind: 'send_message', body: 'Hello' });
    expect(sent[1]?.intent).toMatchObject({
      kind: 'roll_dice',
      expression: '2d6+1',
      hidden: false,
      character_id: null,
    });
  });

  it('players cannot roll hidden', async () => {
    const sent = renderChat('player');
    await userEvent.type(await screen.findByLabelText('Message'), '/gr 1d20{Enter}');
    expect(await screen.findByRole('alert')).toHaveTextContent('Only the GM can roll hidden');
    expect(sent).toHaveLength(0);
  });
});
