import { mockConvertFileSrc } from '@tauri-apps/api/mocks';
import { act, fireEvent, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { MapInspector } from './MapInspector';
import { MapList } from './MapList';
import { MAP_ID, THUMB, renderWithIpc } from './mapListTestSetup';
import { useSelection } from '@/shared/state/selection';
import { useToast } from '@/shared/ui/Toast';

afterEach(() => {
  useSelection.setState({ mapId: null });
  useToast.setState({ message: null });
});

describe('MapList', () => {
  it('shows maps from the snapshot', async () => {
    renderWithIpc(<MapList />);
    expect(await screen.findByText('Crypt')).toBeInTheDocument();
  });

  it('sends create_map with a client-generated v7 id', async () => {
    const { sent } = renderWithIpc(<MapList />);
    await userEvent.click(await screen.findByRole('button', { name: 'Add map' }));
    await waitFor(() => {
      expect(sent).toHaveLength(1);
    });
    const envelope = sent[0];
    expect(envelope?.expected_version).toBeNull();
    expect(envelope?.intent).toMatchObject({ kind: 'create_map', name: 'New map 2' });
    expect(envelope?.intent_id).toMatch(/^[0-9a-f-]{14}7/);
  });

  it('passes the entity version on updates (ADR-0003)', async () => {
    const { sent } = renderWithIpc(<MapList />);
    await userEvent.click(await screen.findByRole('checkbox'));
    await waitFor(() => {
      expect(sent).toHaveLength(1);
    });
    expect(sent[0]).toMatchObject({
      expected_version: 3,
      intent: { kind: 'update_map', visible_to_players: true },
    });
  });

  it.each([
    'contextRename',
    'inlineRename',
    'contextShow',
    'checkboxShow',
    'contextHide',
    'checkboxHide',
  ] as const)('keeps the complete nullable request for %s', async (path) => {
    const f = renderWithIpc(<MapList />);
    await screen.findByText('Crypt');
    const hide = path.endsWith('Hide');
    await act(async () => {
      f.replaceSnapshot({
        ...f.snapshot,
        maps: f.snapshot.maps.map((m) => ({ ...m, visible_to_players: hide, version: 9 })),
      });
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
    await waitFor(() => {
      expect(screen.getByRole('checkbox')).toHaveProperty('checked', hide);
    });
    if (path === 'inlineRename') {
      await userEvent.dblClick(screen.getByText('Crypt'));
      await userEvent.clear(screen.getByRole('textbox', { name: 'Rename' }));
      await userEvent.type(screen.getByRole('textbox', { name: 'Rename' }), 'Named{Enter}');
    } else if (path.startsWith('context')) {
      fireEvent.contextMenu(screen.getByText('Crypt'));
      await userEvent.click(
        screen.getByRole('menuitem', {
          name:
            path === 'contextRename' ? 'Rename' : hide ? 'Hide from players' : 'Show to players',
        }),
      );
      if (path === 'contextRename') {
        await userEvent.clear(screen.getByRole('textbox', { name: 'Rename' }));
        await userEvent.type(screen.getByRole('textbox', { name: 'Rename' }), 'Named');
        await userEvent.click(screen.getByRole('button', { name: 'Save' }));
      }
    } else await userEvent.click(screen.getByRole('checkbox'));
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]?.expected_version).toBe(9);
    expect(f.sent[0]?.intent).toEqual({
      kind: 'update_map',
      id: MAP_ID,
      name: path.endsWith('Rename') ? 'Named' : null,
      description: null,
      grid: null,
      visible_to_players: path.endsWith('Rename') ? null : !hide,
    });
  });

  it.each(['context', 'inline'] as const)(
    'keeps the %s rename version policy after a snapshot update',
    async (path) => {
      const f = renderWithIpc(<MapList />);
      await screen.findByText('Crypt');
      if (path === 'context') {
        fireEvent.contextMenu(screen.getByText('Crypt'));
        await userEvent.click(screen.getByRole('menuitem', { name: 'Rename' }));
      } else await userEvent.dblClick(screen.getByText('Crypt'));
      const input = screen.getByRole('textbox', { name: 'Rename' });
      await userEvent.clear(input);
      await userEvent.type(input, 'Draft');
      await act(async () => {
        f.replaceSnapshot({
          ...f.snapshot,
          maps: f.snapshot.maps.map((m) => ({ ...m, name: 'Server name', version: 9 })),
        });
        await new Promise((resolve) => setTimeout(resolve, 0));
      });
      expect(screen.getByRole('textbox', { name: 'Rename' })).toBe(input);
      expect(input).toHaveValue('Draft');
      if (path === 'context') await userEvent.click(screen.getByRole('button', { name: 'Save' }));
      else await userEvent.keyboard('{Enter}');
      await waitFor(() => {
        expect(f.sent).toHaveLength(1);
      });
      expect(f.sent[0]?.expected_version).toBe(path === 'context' ? 3 : 9);
    },
  );

  it('shows a localized message when the core rejects an intent', async () => {
    renderWithIpc(<MapList />, {
      outcome: { status: 'rejected', reason: { code: 'stale_version', current: 4 } },
    });
    await userEvent.click(await screen.findByRole('button', { name: 'Delete' }));
    await userEvent.click(screen.getByRole('button', { name: 'Delete?' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('Someone changed this before you');
  });

  it('deletes only after a confirming second click', async () => {
    const { sent } = renderWithIpc(<MapList />);
    await userEvent.click(await screen.findByRole('button', { name: 'Delete' }));
    expect(sent).toHaveLength(0);
    // Clicking elsewhere disarms the button.
    await userEvent.click(document.body);
    expect(screen.queryByRole('button', { name: 'Delete?' })).not.toBeInTheDocument();
    expect(sent).toHaveLength(0);

    await userEvent.click(screen.getByRole('button', { name: 'Delete' }));
    await userEvent.click(screen.getByRole('button', { name: 'Delete?' }));
    await waitFor(() => {
      expect(sent).toHaveLength(1);
    });
    expect(sent[0]).toMatchObject({
      expected_version: 3,
      intent: { kind: 'delete_map', id: MAP_ID },
    });
  });

  it('imports an image, selects the new map and reports a downscale', async () => {
    const newMap = '0190a000-0000-7000-8000-000000000009';
    const { commands } = renderWithIpc(<MapList />, {
      imported: { map_id: newMap, downscaled: true, source_width: 20000, source_height: 9000 },
    });
    await userEvent.click(await screen.findByRole('button', { name: 'Import image…' }));
    await waitFor(() => {
      expect(useSelection.getState().mapId).toBe(newMap);
    });
    expect(commands).toContain('asset_import_map');
    expect(useToast.getState().message).toContain('20000×9000');
  });

  it('does nothing when the file dialog is cancelled', async () => {
    const { commands } = renderWithIpc(<MapList />, { imported: null });
    await userEvent.click(await screen.findByRole('button', { name: 'Import image…' }));
    await waitFor(() => {
      expect(commands).toContain('asset_import_map');
    });
    expect(useSelection.getState().mapId).toBeNull();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('shows a localized message for a rejected image', async () => {
    renderWithIpc(<MapList />, {
      imported: { error: { kind: 'user', code: 'asset_svg', message: 'svg' } },
    });
    await userEvent.click(await screen.findByRole('button', { name: 'Import image…' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('SVG images are not supported');
  });

  it('hides image import from players', async () => {
    renderWithIpc(<MapList />, { role: 'player' });
    expect(await screen.findByText('Crypt')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Import image…' })).not.toBeInTheDocument();
  });
});

describe('MapInspector', () => {
  it('shows the background thumbnail served by the dnd-asset scheme', async () => {
    mockConvertFileSrc('windows');
    useSelection.setState({ mapId: MAP_ID });
    renderWithIpc(<MapInspector />);
    const img = await screen.findByRole('img', { name: 'crypt.png' });
    expect(img).toHaveAttribute('src', `http://dnd-asset.localhost/${THUMB}`);
    expect(screen.getByText('4000 × 3000')).toBeInTheDocument();
  });
});
