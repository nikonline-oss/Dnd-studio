import { act, fireEvent, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { CharacterEditor } from './CharacterEditor';
import { accepted, character, deferred, readyCharacters } from './characterListTestSetup';
import type { IntentOutcome } from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';
vi.mock('@/shared/ui/CodeEditor', async () => ({
  CodeEditor: (await import('./characterTestCodeEditor')).TestCharacterCodeEditor,
}));
afterEach(() => {
  useSelection.getState().reset();
});

describe('raw character sheet state and validation', () => {
  it.each([
    ['{', 'Not valid JSON'],
    ['null', 'The sheet must be a JSON object'],
    ['[]', 'The sheet must be a JSON object'],
    ['"text"', 'The sheet must be a JSON object'],
    ['{"nested":[{"v":1.5}]}', 'Numbers must be whole'],
    ['{"v":9007199254740992}', 'Numbers must be whole'],
  ])('rejects %s using the existing public error', async (text, error) => {
    const c = character();
    const f = await readyCharacters({ node: <CharacterEditor characterId={c.id} /> });
    fireEvent.change(screen.getByRole('textbox', { name: 'Sheet (JSON)' }), {
      target: { value: text },
    });
    expect(screen.getByRole('alert')).toHaveTextContent(error);
    expect(screen.getByRole('button', { name: 'Save sheet' })).toBeDisabled();
    expect(f.sent).toHaveLength(0);
  });
  it.each(['{"nested":[0,true,"text",null,{"v":-9}]}', '{"v":9007199254740991}', ' { "hp": 10 } '])(
    'saves valid text %s exactly as typed',
    async (text) => {
      const c = character();
      const f = await readyCharacters({ node: <CharacterEditor characterId={c.id} /> });
      expect(screen.getByRole('button', { name: 'Save sheet' })).toBeDisabled();
      fireEvent.change(screen.getByRole('textbox', { name: 'Sheet (JSON)' }), {
        target: { value: text },
      });
      expect(screen.queryByRole('alert')).not.toBeInTheDocument();
      await userEvent.click(screen.getByRole('button', { name: 'Save sheet' }));
      expect(f.sent[0]).toMatchObject({
        expected_version: 4,
        intent: { kind: 'update_character', id: c.id, name: null, sheet_json: text },
      });
    },
  );
  it('keeps raw pending separate from editor pending and leaves the draft after accepted save', async () => {
    const gate = deferred<IntentOutcome>();
    const c = character();
    const f = await readyCharacters({
      node: <CharacterEditor characterId={c.id} />,
      respond: () => gate.promise,
    });
    fireEvent.change(screen.getByRole('textbox', { name: 'Sheet (JSON)' }), {
      target: { value: '{"new":1}' },
    });
    await userEvent.click(screen.getByRole('button', { name: 'Save sheet' }));
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Save sheet' })).toBeDisabled();
    });
    expect(screen.getByRole('button', { name: 'Submit for approval' })).toBeEnabled();
    await act(async () => {
      gate.resolve(accepted);
      await gate.promise;
    });
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Save sheet' })).toBeEnabled();
    });
    expect(screen.getByRole('textbox', { name: 'Sheet (JSON)' })).toHaveValue('{"new":1}');
    expect(f.sent).toHaveLength(1);
  });
  it('keeps raw mutation error independent of metadata mutation and clears it only on version remount', async () => {
    const c = character();
    const f = await readyCharacters({
      node: <CharacterEditor characterId={c.id} />,
      respond: () => ({ status: 'rejected', reason: { code: 'forbidden' } }),
    });
    fireEvent.change(screen.getByRole('textbox', { name: 'Sheet (JSON)' }), {
      target: { value: '{"new":1}' },
    });
    await userEvent.click(screen.getByRole('button', { name: 'Save sheet' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('You are not allowed');
    expect(screen.getByRole('textbox', { name: 'Sheet (JSON)' })).toHaveValue('{"new":1}');
    f.respondWith(() => accepted);
    fireEvent.doubleClick(screen.getByText('Aria'));
    fireEvent.change(screen.getByRole('textbox', { name: 'Rename' }), {
      target: { value: 'Name' },
    });
    fireEvent.keyDown(screen.getByRole('textbox', { name: 'Rename' }), { key: 'Enter' });
    await waitFor(() => {
      expect(f.sent).toHaveLength(2);
    });
    expect(screen.getByRole('alert')).toHaveTextContent('You are not allowed');
    f.replaceCharacters([{ ...c, version: 10 }]);
    await waitFor(() => {
      expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    });
    expect(screen.getByRole('textbox', { name: 'Sheet (JSON)' })).toHaveValue(c.sheet_json);
  });
});
