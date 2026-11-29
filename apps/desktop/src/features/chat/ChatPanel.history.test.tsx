import { act, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ME, setupChat, systemMessage } from './chatTestSetup';
import type { ChatMessageDto } from '@/shared/ipc/client';

const message = (id: string, body: string): ChatMessageDto => ({
  ...systemMessage,
  id,
  body,
  kind: 'text',
  system: null,
  sender: ME,
});
afterEach(() => vi.restoreAllMocks());
describe('chat history and lifetime', () => {
  it('keeps first occurrence order with snapshot content winning over an overlapping history page', async () => {
    const f = setupChat('player', [message('b', 'Fresh B'), message('c', 'Fresh C')], () =>
      Promise.resolve([
        message('a', 'Earlier A'),
        message('b', 'Old B'),
        message('d', 'Earlier D'),
      ]),
    );
    await userEvent.click(await screen.findByRole('button', { name: 'Load earlier messages' }));
    await screen.findByText('Earlier A');
    expect([...f.container.querySelectorAll('.chat-text')].map((el) => el.textContent)).toEqual([
      'Earlier A',
      'Fresh B',
      'Earlier D',
      'Fresh C',
    ]);
    expect(screen.queryByText('Old B')).not.toBeInTheDocument();
  });
  it('scrolls only on recent length and feed, retaining history and draft across statistics', async () => {
    const scroll = vi.spyOn(Element.prototype, 'scrollIntoView');
    const f = setupChat('player', [message('b', 'Recent')], () =>
      Promise.resolve([message('a', 'Earlier')]),
    );
    const input = await screen.findByRole('textbox', { name: 'Message' });
    await screen.findByText('Recent');
    scroll.mockClear();
    await userEvent.type(input, 'draft');
    expect(scroll).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole('button', { name: 'Load earlier messages' }));
    await screen.findByText('Earlier');
    expect(scroll).not.toHaveBeenCalled();
    await act(async () => {
      f.replaceSnapshot({ ...f.snapshot, chat: [message('b', 'Edited')] });
      await Promise.resolve();
    });
    await screen.findByText('Edited');
    expect(scroll).not.toHaveBeenCalled();
    await act(async () => {
      f.replaceSnapshot({ ...f.snapshot, chat: [message('b', 'Edited'), message('c', 'Newest')] });
      await Promise.resolve();
    });
    await screen.findByText('Newest');
    await waitFor(() => {
      expect(scroll).toHaveBeenCalledTimes(1);
    });
    expect(scroll).toHaveBeenLastCalledWith({ block: 'end' });
    await userEvent.click(screen.getByRole('button', { name: 'Mine' }));
    expect(scroll).toHaveBeenCalledTimes(2);
    expect(f.calls.filter((c) => c === 'roll_statistics')).toHaveLength(0);
    await userEvent.click(screen.getByRole('button', { name: 'Statistics' }));
    await screen.findByText('No visible rolls yet.');
    expect(f.calls.filter((c) => c === 'roll_statistics')).toHaveLength(1);
    expect(screen.queryByRole('textbox', { name: 'Message' })).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'All' }));
    expect(screen.getByRole('textbox', { name: 'Message' })).toHaveValue('draft');
    expect(screen.getByText('Earlier')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Load earlier messages' })).not.toBeInTheDocument();
    expect(scroll).toHaveBeenCalledTimes(3);
  });
});
