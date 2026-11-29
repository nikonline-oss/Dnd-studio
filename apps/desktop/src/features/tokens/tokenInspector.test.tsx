import { mountInspector } from './tokenInspectorTestSetup';
import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { TokenInspector } from './TokenInspector';
import type { Role, TokenField } from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';
function setup(role: Role, linked = true, fields?: TokenField[]) {
  return mountInspector(<TokenInspector />, { role, linked, ...(fields ? { fields } : {}) }).sent;
}
describe('TokenInspector', () => {
  it('shows the token and its character', async () => {
    setup('gm');
    expect(await screen.findByText('Restless Knight')).toBeInTheDocument();
    expect(screen.getByText('Token of Knight')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Open character sheet' }));
    expect(useSelection.getState()).toMatchObject({
      active: { kind: 'character', id: 'c1' },
      center: 'character',
    });
  });

  it('lets a player open the linked character sheet', async () => {
    setup('player');
    await userEvent.click(await screen.findByRole('button', { name: 'Open character sheet' }));
    expect(useSelection.getState().active).toEqual({ kind: 'character', id: 'c1' });
  });

  it('does not show a sheet action for an unlinked token', async () => {
    setup('gm', false);
    expect(await screen.findByText('Restless Knight')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Open character sheet' })).not.toBeInTheDocument();
  });

  it('GM changes the layer, size and visibility with the token version', async () => {
    const sent = setup('gm');
    await userEvent.selectOptions(await screen.findByRole('combobox', { name: 'Layer' }), 'gm');
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Size' }), '2');
    await userEvent.click(screen.getByRole('checkbox', { name: /Visible to players/ }));
    await waitFor(() => {
      expect(sent).toHaveLength(3);
    });
    expect(sent.map((e) => e.expected_version)).toEqual([4, 4, 4]);
    expect(sent.map((e) => e.intent)).toMatchObject([
      { kind: 'update_token', id: 't1', layer: 'gm', name: null, scale: null },
      { kind: 'update_token', id: 't1', scale: 2, layer: null },
      { kind: 'update_token', id: 't1', visible: false, layer: null },
    ]);
  });

  it('GM changes the disposition with the token version', async () => {
    const sent = setup('gm');
    await userEvent.selectOptions(
      await screen.findByRole('combobox', { name: 'Disposition' }),
      'enemy',
    );
    await waitFor(() => {
      expect(sent).toHaveLength(1);
    });
    expect(sent[0]?.intent).toMatchObject({
      kind: 'update_token',
      id: 't1',
      disposition: 'enemy',
    });
    expect(sent[0]?.expected_version).toBe(4);
  });

  it('GM renames on blur; an unchanged name sends nothing', async () => {
    const sent = setup('gm');
    const name = await screen.findByRole('textbox', { name: 'Name' });
    await userEvent.click(name);
    await userEvent.tab();
    expect(sent).toHaveLength(0);
    await userEvent.clear(name);
    await userEvent.type(name, 'Fallen Knight{Enter}');
    await waitFor(() => {
      expect(sent).toHaveLength(1);
    });
    expect(sent[0]?.intent).toMatchObject({ kind: 'update_token', name: 'Fallen Knight' });
  });

  it('deleting needs a second click and clears the selection', async () => {
    const sent = setup('gm');
    await userEvent.click(await screen.findByRole('button', { name: 'Delete' }));
    expect(sent).toHaveLength(0);
    await userEvent.click(screen.getByRole('button', { name: 'Delete?' }));
    await waitFor(() => {
      expect(sent).toHaveLength(1);
    });
    expect(sent[0]).toMatchObject({
      expected_version: 4,
      intent: { kind: 'delete_token', id: 't1' },
    });
    expect(useSelection.getState()).toMatchObject({ tokenId: null, inspect: 'map' });
  });

  it('a player draws only the rows the server opened', async () => {
    setup('player', true, ['size']);
    expect(await screen.findByText('Unknown')).toBeInTheDocument();
    expect(screen.queryByText('Restless Knight')).not.toBeInTheDocument();
    expect(screen.queryByText('Token of Knight')).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Open character sheet' })).not.toBeInTheDocument();
    expect(screen.getByText('1 cell')).toBeInTheDocument();
  });

  it('a player sees the position row when the policy opens it', async () => {
    setup('player', true, ['name', 'character', 'position']);
    expect(await screen.findByText('Restless Knight')).toBeInTheDocument();
    expect(screen.getByText('Position')).toBeInTheDocument();
    expect(screen.queryByText('Size')).not.toBeInTheDocument();
  });

  it('players see the token read-only', async () => {
    setup('player');
    expect(await screen.findByText('Restless Knight')).toBeInTheDocument();
    expect(screen.queryByRole('combobox', { name: 'Layer' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Delete' })).not.toBeInTheDocument();
  });
});
