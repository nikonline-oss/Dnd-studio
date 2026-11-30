import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { CharacterEditor } from './CharacterEditor';
import { accepted, character, deferred, readyCharacters } from './characterListTestSetup';
import { useSelection } from '@/shared/state/selection';
import type { IntentOutcome } from '@/shared/ipc/client';
vi.mock('@/shared/ui/CodeEditor', async () => ({
  CodeEditor: (await import('./characterTestCodeEditor')).TestCharacterCodeEditor,
}));
afterEach(() => {
  useSelection.getState().reset();
});
async function openDelete() {
  fireEvent.contextMenu(screen.getByText('Aria'));
  await userEvent.click(screen.getByRole('menuitem', { name: 'Delete character' }));
  return screen.getByRole('dialog', { name: 'Delete character' });
}

describe('character lifecycle packets from public list/editor actions', () => {
  it.each([
    ['list', 'draft', 'Submit for approval', 'submit_character'],
    ['list', 'pending_approval', 'Approve', 'approve_character'],
    ['list', 'pending_approval', 'Return for changes', 'return_character'],
    ['list', 'active', 'Archive', 'archive_character'],
    ['editor', 'draft', 'Submit for approval', 'submit_character'],
    ['editor', 'pending_approval', 'Approve', 'approve_character'],
    ['editor', 'pending_approval', 'Return for changes', 'return_character'],
    ['editor', 'active', 'Archive', 'archive_character'],
  ] as const)('keeps the %s/%s/%s request and version', async (source, status, label, kind) => {
    const c = character({ status });
    const f = await readyCharacters({
      characters: [c],
      ...(source === 'editor' ? { node: <CharacterEditor characterId={c.id} /> } : {}),
    });
    if (source === 'list') {
      fireEvent.contextMenu(screen.getByText('Aria'));
      await userEvent.click(screen.getByRole('menuitem', { name: label }));
    } else await userEvent.click(screen.getByRole('button', { name: label }));
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]).toMatchObject({ expected_version: 4, intent: { kind, id: c.id } });
    expect(f.sent[0]?.intent).toEqual({ kind, id: c.id });
    expect(f.sent[0]?.intent_id).toMatch(/^[\da-f]{8}-[\da-f]{4}-7/);
  });
  it.each(['list', 'editor'] as const)(
    'preserves the %s captured/current version after a snapshot update',
    async (source) => {
      const c = character();
      const f = await readyCharacters({
        characters: [c],
        ...(source === 'editor' ? { node: <CharacterEditor characterId={c.id} /> } : {}),
      });
      if (source === 'list') fireEvent.contextMenu(screen.getByText('Aria'));
      f.replaceCharacters([{ ...c, name: 'Fresh', version: 22 }]);
      await waitFor(() => {
        expect(screen.getByText('Fresh')).toBeInTheDocument();
      });
      await userEvent.click(
        screen.getByRole(source === 'list' ? 'menuitem' : 'button', {
          name: 'Submit for approval',
        }),
      );
      expect(f.sent[0]).toMatchObject({
        expected_version: source === 'list' ? 4 : 22,
        intent: { kind: 'submit_character', id: c.id },
      });
    },
  );
  it('captures delete DTO/name/version until success, independently of newer snapshot data', async () => {
    const gate = deferred<IntentOutcome>();
    const f = await readyCharacters({ respond: () => gate.promise });
    const dialog = await openDelete();
    f.replaceCharacters([character({ name: 'Fresh', version: 22 })]);
    await waitFor(() => {
      expect(screen.getByText('Fresh')).toBeInTheDocument();
    });
    expect(dialog).toHaveTextContent('Delete character “Aria”?');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Delete character' }));
    expect(f.sent[0]).toMatchObject({
      expected_version: 4,
      intent: { kind: 'delete_character', id: character().id },
    });
    expect(dialog).toBeInTheDocument();
    await act(async () => {
      gate.resolve(accepted);
      await gate.promise;
    });
    await waitFor(() => {
      expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    });
    expect(f.sent).toHaveLength(1);
  });
  it('keeps delete error visible in the list and dialog until explicit cancellation', async () => {
    const f = await readyCharacters({
      respond: () => ({ status: 'rejected', reason: { code: 'forbidden' } }),
    });
    const dialog = await openDelete();
    await userEvent.click(within(dialog).getByRole('button', { name: 'Delete character' }));
    await waitFor(() => {
      expect(screen.getAllByRole('alert')).toHaveLength(2);
    });
    expect(within(dialog).getByRole('alert')).toHaveTextContent('You are not allowed to do this');
    await userEvent.click(within(dialog).getByText('Cancel', { selector: 'button' }));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(screen.getByRole('alert')).toHaveTextContent('You are not allowed');
    expect(f.sent).toHaveLength(1);
  });
  it('preserves pending delete dismissal differences: header/Escape/backdrop blocked, footer cancel enabled', async () => {
    const gate = deferred<IntentOutcome>();
    const f = await readyCharacters({ respond: () => gate.promise });
    const dialog = await openDelete();
    await userEvent.click(within(dialog).getByRole('button', { name: 'Delete character' }));
    await waitFor(() => {
      expect(within(dialog).getByRole('button', { name: 'Delete character' })).toBeDisabled();
    });
    const close = within(dialog).getAllByRole('button', { name: 'Cancel' });
    expect(close[0]).toBeDisabled();
    expect(close[1]).toBeEnabled();
    fireEvent.keyDown(dialog, { key: 'Escape' });
    fireEvent.mouseDown(dialog.parentElement as HTMLElement);
    expect(dialog).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Add PC' })).toBeDisabled();
    await userEvent.click(within(dialog).getByText('Cancel', { selector: 'button' }));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    await act(async () => {
      gate.resolve(accepted);
      await gate.promise;
    });
    expect(f.sent).toHaveLength(1);
  });
  it.each(['Escape', 'header', 'footer'] as const)(
    'cancels idle deletion through %s without dispatch',
    async (route) => {
      const f = await readyCharacters();
      const dialog = await openDelete();
      if (route === 'Escape') await userEvent.keyboard('{Escape}');
      else if (route === 'header')
        await userEvent.click(
          within(dialog).getAllByRole('button', { name: 'Cancel' })[0] as HTMLElement,
        );
      else await userEvent.click(within(dialog).getByText('Cancel', { selector: 'button' }));
      expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
      expect(f.sent).toHaveLength(0);
    },
  );
  it('retains the captured menu DTO when role/status changes without inventing a reset', async () => {
    const f = await readyCharacters();
    fireEvent.contextMenu(screen.getByText('Aria'));
    f.replaceCharacters([character({ name: 'Changed', status: 'archived', version: 30 })]);
    await waitFor(() => {
      expect(screen.getByText('Changed')).toBeInTheDocument();
    });
    expect(screen.getByRole('menuitem', { name: 'Submit for approval' })).toBeInTheDocument();
    f.replaceRole('spectator');
    await waitFor(() => {
      expect(
        screen.queryByRole('menuitem', { name: 'Submit for approval' }),
      ).not.toBeInTheDocument();
    });
    expect(screen.getByRole('menuitem', { name: 'Open character sheet' })).toBeInTheDocument();
    expect(f.sent).toHaveLength(0);
  });
});
