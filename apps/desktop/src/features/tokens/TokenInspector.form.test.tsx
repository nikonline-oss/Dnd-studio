import { mountInspector, token } from './tokenInspectorTestSetup';
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { TokenInspector } from './TokenInspector';
import { useSelection } from '@/shared/state/selection';

describe('token form boundaries', () => {
  it.each(['gm', 'co_gm', 'player', 'spectator'] as const)(
    'keeps %s role and explicit empty recipient fields',
    async (role) => {
      mountInspector(<TokenInspector />, { role, fields: [] });
      if (role === 'gm' || role === 'co_gm')
        expect(await screen.findByRole('combobox', { name: 'Layer' })).toBeInTheDocument();
      else {
        await screen.findByText('Unknown');
        expect(screen.queryByRole('combobox')).not.toBeInTheDocument();
        expect(screen.queryByText('Size')).not.toBeInTheDocument();
        expect(
          screen.queryByRole('button', { name: 'Open character sheet' }),
        ).not.toBeInTheDocument();
      }
    },
  );
  it.each(['player', 'spectator'] as const)(
    'keeps the legacy base fields for %s without a recipient view',
    async (role) => {
      mountInspector(<TokenInspector />, { role });
      await screen.findByText('Restless Knight');
      expect(screen.getByText('1 cell')).toBeInTheDocument();
      expect(screen.getByRole('button', { name: 'Open character sheet' })).toBeInTheDocument();
      expect(screen.queryByText('Position')).not.toBeInTheDocument();
      expect(screen.queryByText('Disposition')).not.toBeInTheDocument();
    },
  );
  it('shows the empty inspector for a missing selected token', async () => {
    mountInspector(<TokenInspector />, { extra: { tokens: [] } });
    expect(await screen.findByText('Nothing selected')).toBeInTheDocument();
    expect(screen.queryByRole('textbox')).not.toBeInTheDocument();
  });
  it('preserves a custom scale in numeric order, legacy disposition and rounded rotation', async () => {
    mountInspector(<TokenInspector />, { token: { ...token, scale: 2.5, rotation: 37.4 } });
    const scale = await screen.findByRole('combobox', { name: 'Size' });
    expect(
      within(scale)
        .getAllByRole<HTMLOptionElement>('option')
        .map((e) => e.value),
    ).toEqual(['0.5', '1', '2', '2.5', '3', '4']);
    expect(scale).toHaveValue('2.5');
    expect(screen.getByRole('combobox', { name: 'Disposition' })).toHaveValue('neutral');
    expect(screen.getByRole('spinbutton', { name: 'Rotation, °' })).toHaveValue(37);
  });
  it.each([
    ['', ''],
    ['  Changed  ', 'Changed'],
  ])('sends trimmed name %j without adding inspector', async (value, expected) => {
    const f = mountInspector(<TokenInspector />);
    const name = await screen.findByRole('textbox', { name: 'Name' });
    await userEvent.clear(name);
    if (value) await userEvent.type(name, value);
    await userEvent.keyboard('{Enter}');
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]?.intent).toEqual({
      kind: 'update_token',
      id: token.id,
      name: expected,
      rotation: null,
      scale: null,
      layer: null,
      visible: null,
      disposition: null,
    });
    expect(f.sent[0]?.expected_version).toBe(4);
  });
  it.each([
    ['', 0],
    ['0', 0],
    ['37.2', 37.2],
    ['37', null],
  ] as const)('keeps numeric rotation blur %s', async (value, expected) => {
    const f = mountInspector(<TokenInspector />, { token: { ...token, rotation: 37.4 } });
    const field = await screen.findByRole('spinbutton', { name: 'Rotation, °' });
    fireEvent.change(field, { target: { value } });
    fireEvent.blur(field);
    if (expected === null) expect(f.sent).toHaveLength(0);
    else {
      await waitFor(() => {
        expect(f.sent).toHaveLength(1);
      });
      expect(f.sent[0]?.intent).toEqual({
        kind: 'update_token',
        id: token.id,
        name: null,
        rotation: expected,
        scale: null,
        layer: null,
        visible: null,
        disposition: null,
      });
    }
  });
  it('retains drafts on same-version data, resets them on a new version or token id', async () => {
    const f = mountInspector(<TokenInspector />);
    const field = await screen.findByRole('textbox', { name: 'Name' });
    fireEvent.change(field, { target: { value: 'Draft' } });
    act(() => {
      f.replaceSnapshot({ ...f.snapshot(), tokens: [{ ...token, name: 'Server name' }] });
    });
    await screen.findByText('Server name');
    expect(screen.getByRole('textbox', { name: 'Name' })).toBe(field);
    expect(field).toHaveValue('Draft');
    act(() => {
      f.replaceSnapshot({ ...f.snapshot(), tokens: [{ ...token, name: 'Version 5', version: 5 }] });
    });
    await waitFor(() => {
      expect(screen.getByRole('textbox', { name: 'Name' })).not.toBe(field);
    });
    const replaced = screen.getByRole('textbox', { name: 'Name' });
    expect(replaced).toHaveValue('Version 5');
    fireEvent.change(replaced, { target: { value: 'New draft' } });
    act(() => {
      f.replaceSnapshot({
        ...f.snapshot(),
        tokens: [{ ...token, id: 't2', name: 'Other', rotation: 12 }],
      });
      useSelection.getState().selectToken('t2');
    });
    await waitFor(() => {
      expect(screen.getByRole('textbox', { name: 'Name' })).toHaveValue('Other');
    });
    expect(screen.getByRole('textbox', { name: 'Name' })).not.toBe(replaced);
    expect(screen.getByRole('spinbutton', { name: 'Rotation, °' })).toHaveValue(12);
    expect(f.sent).toHaveLength(0);
  });
  it('keeps an update error and draft in this form', async () => {
    const f = mountInspector(<TokenInspector />);
    f.respondWith(() => ({ status: 'rejected', reason: { code: 'forbidden' } }));
    const field = await screen.findByRole('textbox', { name: 'Name' });
    fireEvent.change(field, { target: { value: 'Rejected' } });
    fireEvent.blur(field);
    await screen.findByRole('alert');
    expect(field).toHaveValue('Rejected');
    expect(screen.getByRole('button', { name: 'Delete' })).toBeEnabled();
    expect(f.sent).toHaveLength(1);
  });
  it.each(['accepted', 'rejected'] as const)(
    'deselects immediately before delete becomes %s',
    async (outcome) => {
      const f = mountInspector(<TokenInspector />);
      let complete: (value: unknown) => void = () => {};
      f.respondWith(
        () =>
          new Promise((resolve) => {
            complete = resolve;
          }),
      );
      await userEvent.click(await screen.findByRole('button', { name: 'Delete' }));
      await userEvent.click(screen.getByRole('button', { name: 'Delete?' }));
      await screen.findByText('Nothing selected');
      expect(useSelection.getState()).toMatchObject({ tokenId: null, inspect: 'map' });
      expect(f.sent).toHaveLength(1);
      expect(f.sent[0]).toMatchObject({
        expected_version: 4,
        intent: { kind: 'delete_token', id: token.id },
      });
      await act(async () => {
        complete(
          outcome === 'accepted'
            ? { status: 'accepted', seq: 2 }
            : { status: 'rejected', reason: { code: 'forbidden' } },
        );
        await new Promise((resolve) => setTimeout(resolve, 0));
      });
      expect(useSelection.getState().tokenId).toBeNull();
    },
  );
});
