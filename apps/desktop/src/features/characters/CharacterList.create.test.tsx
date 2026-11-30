import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { accepted, character, deferred, ME, readyCharacters } from './characterListTestSetup';
import { useSelection } from '@/shared/state/selection';
import type { IntentOutcome } from '@/shared/ipc/client';
afterEach(() => {
  useSelection.getState().reset();
});

describe('character creation dialog integration', () => {
  it.each([
    ['toolbar', 'pc'],
    ['toolbar', 'npc'],
    ['context', 'pc'],
    ['context', 'npc'],
  ] as const)('opens %s/%s and selects the new id after accepted create', async (source, kind) => {
    const f = await readyCharacters();
    const name = kind === 'pc' ? 'Add PC' : 'Add NPC';
    if (source === 'toolbar') await userEvent.click(screen.getByRole('button', { name }));
    else {
      fireEvent.contextMenu(screen.getByRole('list', { name: 'Characters' }));
      await userEvent.click(screen.getByRole('menuitem', { name }));
    }
    const dialog = screen.getByRole('dialog', { name });
    const input = within(dialog).getByRole('textbox', { name: 'Name' });
    expect(input).toHaveFocus();
    fireEvent.change(input, { target: { value: '  Chosen name  ' } });
    await userEvent.click(within(dialog).getByRole('button', { name: 'Create' }));
    await waitFor(() => {
      expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    });
    expect(f.sent).toHaveLength(1);
    expect(f.sent[0]).toMatchObject({
      expected_version: null,
      intent: {
        kind: 'create_character',
        character_kind: kind,
        name: 'Chosen name',
        owner: kind === 'npc' ? null : ME,
        sheet_json: '{}',
      },
    });
    const intent = f.sent[0]?.intent;
    if (intent?.kind !== 'create_character') throw Error('missing create');
    expect(useSelection.getState().characterId).toBe(intent.id);
  });
  it('keeps player kind fixed and supports cancellation without a request', async () => {
    const f = await readyCharacters({ role: 'player' });
    await userEvent.click(screen.getByRole('button', { name: 'Add PC' }));
    const dialog = screen.getByRole('dialog');
    expect(within(dialog).queryByRole('radio')).not.toBeInTheDocument();
    await userEvent.click(within(dialog).getByText('Cancel', { selector: 'button' }));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(f.sent).toHaveLength(0);
  });
  it('preserves kind/default-name behavior and a typed draft across parent snapshots', async () => {
    const f = await readyCharacters();
    await userEvent.click(screen.getByRole('button', { name: 'Add NPC' }));
    const input = screen.getByRole('textbox', { name: 'Name' });
    expect(input).toHaveValue('New NPC');
    await userEvent.click(screen.getByRole('radio', { name: 'Player character' }));
    expect(input).toHaveValue('New hero');
    fireEvent.change(input, { target: { value: 'Mine' } });
    await userEvent.click(screen.getByRole('radio', { name: 'Non-player character' }));
    expect(input).toHaveValue('Mine');
    f.replaceCharacters([character({ name: 'Updated', version: 10 })]);
    await waitFor(() => {
      expect(screen.getByText('Updated')).toBeInTheDocument();
    });
    expect(screen.getByRole('textbox', { name: 'Name' })).toBe(input);
    expect(input).toHaveValue('Mine');
    expect(f.sent).toHaveLength(0);
  });
  it('keeps the child create mutation pending separately from parent toolbar state', async () => {
    const gate = deferred<IntentOutcome>();
    const f = await readyCharacters({ respond: () => gate.promise });
    await userEvent.click(screen.getByRole('button', { name: 'Add PC' }));
    const dialog = screen.getByRole('dialog');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Create' }));
    await waitFor(() => {
      expect(within(dialog).getByRole('button', { name: 'Create' })).toBeDisabled();
    });
    expect(screen.getByRole('button', { name: 'Add PC' })).toBeEnabled();
    expect(screen.getByRole('button', { name: 'Add NPC' })).toBeEnabled();
    await act(async () => {
      gate.resolve(accepted);
      await gate.promise;
    });
    await waitFor(() => {
      expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    });
    expect(f.sent).toHaveLength(1);
  });
});
