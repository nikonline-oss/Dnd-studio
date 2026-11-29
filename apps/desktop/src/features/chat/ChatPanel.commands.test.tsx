import { act, fireEvent, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { ME, setupChat } from './chatTestSetup';
import { useSelection } from '@/shared/state/selection';
import type { CharacterDto } from '@/shared/ipc/client';

afterEach(() => {
  useSelection.getState().reset();
});
const hero: CharacterDto = {
  id: 'hero',
  name: 'Aria',
  kind: 'pc',
  owner: ME,
  status: 'active',
  sheet_json: '{}',
  version: 1,
};
const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;

describe('chat command policies', () => {
  it.each(['gm', 'co_gm', 'player', 'spectator'] as const)(
    'keeps hidden roll rules for %s',
    async (role) => {
      const f = setupChat(role);
      const input = await screen.findByRole('textbox', { name: 'Message' });
      await userEvent.type(input, ' /GMROLL 1d6 {Enter}');
      if (role === 'gm' || role === 'co_gm') {
        await waitFor(() => {
          expect(f.sent).toHaveLength(1);
        });
        expect(f.sent[0]?.intent).toEqual({
          kind: 'roll_dice',
          id: expect.stringMatching(uuid) as unknown,
          expression: '1d6',
          hidden: true,
          character_id: null,
          roll: null,
        });
        expect(f.sent[0]?.expected_version).toBeNull();
        await waitFor(() => expect(input).toHaveValue(''));
      } else {
        expect(await screen.findByRole('alert')).toHaveTextContent('Only the GM can roll hidden');
        expect(f.sent).toHaveLength(0);
        expect(input).toHaveValue(' /GMROLL 1d6 ');
        await userEvent.clear(input);
        await userEvent.type(input, '/r 1d6{Enter}');
        await waitFor(() => {
          expect(f.sent).toHaveLength(1);
        });
        expect(screen.queryByRole('alert')).not.toBeInTheDocument();
      }
    },
  );
  it.each([
    ['gm', 'other', 'hero'],
    ['co_gm', 'other', 'hero'],
    ['player', ME, 'hero'],
    ['spectator', ME, 'hero'],
    ['player', 'other', null],
    ['spectator', 'other', null],
  ] as const)(
    'uses selected character for %s owner %s as %s',
    async (role, owner, character_id) => {
      const f = setupChat(role, [], undefined, [{ ...hero, owner }]);
      await screen.findByRole('textbox', { name: 'Message' });
      await act(async () => {
        useSelection.getState().selectCharacter(hero.id);
        await Promise.resolve();
      });
      if (character_id) expect(await screen.findByText('Rolling as Aria')).toBeInTheDocument();
      await userEvent.type(
        screen.getByRole('textbox', { name: 'Message' }),
        '/r @str + 1d20{Enter}',
      );
      await waitFor(() => {
        expect(f.sent).toHaveLength(1);
      });
      expect(f.sent[0]?.intent).toEqual({
        kind: 'roll_dice',
        id: expect.stringMatching(uuid) as unknown,
        expression: '@str + 1d20',
        hidden: false,
        character_id,
        roll: null,
      });
      expect(f.sent[0]?.expected_version).toBeNull();
    },
  );
  it('uses fresh ownership and selection while retaining the draft', async () => {
    const f = setupChat('player', [], undefined, [hero]);
    const input = await screen.findByRole('textbox', { name: 'Message' });
    await act(async () => {
      useSelection.getState().selectCharacter(hero.id);
      await Promise.resolve();
    });
    await screen.findByText('Rolling as Aria');
    await userEvent.type(input, '/r 1d6');
    await act(async () => {
      f.replaceSnapshot({
        ...f.snapshot,
        characters: [{ ...hero, owner: 'other', name: 'Changed' }],
      });
      await Promise.resolve();
    });
    await waitFor(() => expect(screen.queryByText('Rolling as Aria')).not.toBeInTheDocument());
    expect(screen.getByRole('textbox', { name: 'Message' })).toBe(input);
    expect(input).toHaveValue('/r 1d6');
    await userEvent.keyboard('{Enter}');
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]?.intent).toMatchObject({ kind: 'roll_dice', character_id: null });
    await act(async () => {
      useSelection.getState().selectCharacter('missing');
      await Promise.resolve();
    });
    await userEvent.type(input, '/r 1d8{Enter}');
    await waitFor(() => {
      expect(f.sent).toHaveLength(2);
    });
    expect(f.sent[1]?.intent).toMatchObject({ character_id: null });
  });
  it('sends complete trimmed text requests and clears only on acceptance', async () => {
    const f = setupChat('player');
    const input = await screen.findByRole('textbox', { name: 'Message' });
    let accept: (value: unknown) => void = () => {};
    f.respondWith(
      () =>
        new Promise((resolve) => {
          accept = resolve;
        }),
    );
    await userEvent.type(input, '  /unknown  hi  {Enter}');
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]?.intent).toEqual({
      kind: 'send_message',
      id: expect.stringMatching(uuid) as unknown,
      body: '/unknown  hi',
    });
    expect(f.sent[0]?.intent_id).toMatch(uuid);
    expect(f.sent[0]?.expected_version).toBeNull();
    expect(input).toHaveValue('  /unknown  hi  ');
    expect(screen.getByRole('button', { name: 'Send' })).toBeDisabled();
    await userEvent.clear(input);
    await userEvent.type(input, 'New draft');
    accept({ status: 'accepted', seq: 2 });
    await waitFor(() => expect(input).toHaveValue(''));
  });
  it('keeps a rejected draft and prioritizes submit errors over history errors', async () => {
    const f = setupChat('player', [], () => Promise.reject(new Error('history lost')));
    const input = await screen.findByRole('textbox', { name: 'Message' });
    await userEvent.click(screen.getByRole('button', { name: 'Load earlier messages' }));
    expect(await screen.findByRole('alert')).toBeInTheDocument();
    f.respondWith(() => ({ status: 'rejected', reason: { code: 'forbidden' } }));
    await userEvent.type(input, 'Keep me{Enter}');
    await waitFor(() =>
      expect(screen.getByRole('alert')).toHaveTextContent('You are not allowed to do this'),
    );
    expect(input).toHaveValue('Keep me');
    expect(f.sent).toHaveLength(1);
  });
  it('retains natural form submission while the button is pending and ignores empty commands', async () => {
    const f = setupChat('gm');
    const input = await screen.findByRole('textbox', { name: 'Message' });
    f.respondWith(() => new Promise(() => {}));
    const form = input.closest('form');
    if (!form) throw Error('missing form');
    for (const value of ['   ', '/r', '/gmroll   ']) {
      fireEvent.change(input, { target: { value } });
      fireEvent.submit(form);
    }
    expect(f.sent).toHaveLength(0);
    fireEvent.change(input, { target: { value: 'First' } });
    fireEvent.submit(form);
    await waitFor(() => expect(screen.getByRole('button', { name: 'Send' })).toBeDisabled());
    fireEvent.change(input, { target: { value: 'Second' } });
    fireEvent.submit(form);
    await waitFor(() => {
      expect(f.sent).toHaveLength(2);
    });
    expect(f.sent[1]?.intent).toMatchObject({ kind: 'send_message', body: 'Second' });
  });
});
