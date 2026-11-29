import { act, fireEvent, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { combatant, combat, id, setupInitiative } from './initiativeTestSetup';
import { useSelection } from '@/shared/state/selection';

afterEach(() => {
  useSelection.getState().reset();
});
describe('initiative editor lifetime and validation', () => {
  it.each(['1.5', 'NaN', 'Infinity', '9007199254740992'])(
    'resets unsafe input %s without submitting',
    async (value) => {
      const f = setupInitiative('gm', combat(null), [combatant(3, 9)]);
      const input = await screen.findByRole('textbox', { name: 'Initiative of Goblin 3' });
      fireEvent.change(input, { target: { value } });
      fireEvent.blur(input);
      expect(input).toHaveValue('9');
      expect(f.sent).toHaveLength(0);
    },
  );
  it.each([
    ['', null],
    ['  -8  ', -8],
    ['0', 0],
    ['9007199254740991', 9007199254740991],
  ] as const)('commits %s through blur as %s', async (value, initiative) => {
    const f = setupInitiative('gm', combat(null), [combatant(3, 9)]);
    const input = await screen.findByRole('textbox', { name: 'Initiative of Goblin 3' });
    fireEvent.change(input, { target: { value } });
    fireEvent.blur(input);
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]?.intent).toEqual({ kind: 'set_initiative', id: id(103), initiative });
    expect(f.sent[0]?.expected_version).toBe(3);
  });
  it('keeps same-value no-op, Escape reset and Enter-to-blur', async () => {
    const f = setupInitiative('gm', combat(null), [combatant(3, 9)]);
    const input = await screen.findByRole('textbox', { name: 'Initiative of Goblin 3' });
    await userEvent.click(input);
    fireEvent.change(input, { target: { value: ' 9 ' } });
    await userEvent.keyboard('{Enter}');
    expect(f.sent).toHaveLength(0);
    await userEvent.click(input);
    fireEvent.change(input, { target: { value: '18' } });
    await userEvent.keyboard('{Escape}');
    expect(input).toHaveValue('9');
    expect(input).toHaveFocus();
    expect(f.sent).toHaveLength(0);
    fireEvent.change(input, { target: { value: '18' } });
    await userEvent.keyboard('{Enter}');
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(input).not.toHaveFocus();
  });
  it('preserves a draft on the same version and remounts only the changed combatant version', async () => {
    const f = setupInitiative('gm', combat(null), [combatant(3, 9), combatant(2, 15, 'c-mira')]);
    const input = await screen.findByRole('textbox', { name: 'Initiative of Goblin 3' });
    const other = screen.getByRole('textbox', { name: 'Initiative of Mira' });
    fireEvent.change(input, { target: { value: '21' } });
    await act(async () => {
      f.replaceSnapshot({
        ...f.snapshot,
        combatants: f.snapshot.combatants.map((c) =>
          c.id === id(103) ? { ...c, name: 'Renamed' } : c,
        ),
      });
      await Promise.resolve();
    });
    const same = await screen.findByRole('textbox', { name: 'Initiative of Renamed' });
    expect(same).toBe(input);
    expect(same).toHaveValue('21');
    await act(async () => {
      f.replaceSnapshot({
        ...f.snapshot,
        combatants: f.snapshot.combatants.map((c) =>
          c.id === id(103) ? { ...c, initiative: 4, version: 4 } : c,
        ),
      });
      await Promise.resolve();
    });
    await waitFor(() => {
      expect(screen.getByRole('textbox', { name: 'Initiative of Renamed' })).toHaveValue('4');
    });
    expect(screen.getByRole('textbox', { name: 'Initiative of Renamed' })).not.toBe(input);
    expect(screen.getByRole('textbox', { name: 'Initiative of Mira' })).toBe(other);
  });
  it('keeps editor pending and errors separate from panel and next-turn mutations', async () => {
    const f = setupInitiative('gm', combat(null), [combatant(3, 9)]);
    const input = await screen.findByRole('textbox', { name: 'Initiative of Goblin 3' });
    let release: (x: unknown) => void = () => {};
    f.respondWith((e) =>
      e.intent.kind === 'set_initiative'
        ? new Promise((resolve) => {
            release = resolve;
          })
        : { status: 'accepted', seq: 2 },
    );
    fireEvent.change(input, { target: { value: '22' } });
    fireEvent.blur(input);
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(screen.getByRole('button', { name: 'First turn' })).toBeEnabled();
    expect(screen.getByRole('button', { name: 'Roll initiative for Goblin 3' })).toBeEnabled();
    fireEvent.change(input, { target: { value: '23' } });
    fireEvent.blur(input);
    await waitFor(() => {
      expect(f.sent).toHaveLength(2);
    });
    release({ status: 'rejected', reason: { code: 'forbidden' } });
    await act(async () => {
      await Promise.resolve();
    });
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    expect(input).toHaveValue('23');
  });
});
