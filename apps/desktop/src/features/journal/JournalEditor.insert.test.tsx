import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { mockConvertFileSrc } from '@tauri-apps/api/mocks';
import { entry, meta, setupJournal } from './journalTestSetup';
import type { AssetDto, Snapshot } from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';
vi.mock('@/shared/ui/CodeEditor', async () => ({
  CodeEditor: (await import('./journalTestCodeEditor')).TestCodeEditor,
}));
afterEach(() => {
  useSelection.getState().reset();
});
const id = '0190a000-0000-7000-8000-000000000099';
const name = '[Raw]\\ name.png';
const asset: AssetDto = {
  id,
  usage: 'token',
  sha256: 'a'.repeat(64),
  mime: 'image/png',
  size_bytes: 100,
  original_name: name,
  width: 10,
  height: 10,
  display_sha256: null,
  thumbnail_sha256: 'b'.repeat(64),
  tiles: [],
  version: 1,
};
const targets = {
  journal: [meta({ id, title: name })],
  maps: [
    {
      id,
      name,
      background_asset_id: null,
      width: 10,
      height: 10,
      grid: { kind: 'none', cell_size: 70, offset_x: 0, offset_y: 0 },
      visible_to_players: true,
      version: 1,
    },
  ],
  characters: [
    { id, name, kind: 'pc', owner: null, status: 'active', sheet_json: '{}', version: 1 },
  ],
  boards: [{ id, name, sort_order: 0, visible_to_players: true, version: 1 }],
  assets: [asset],
  playlists: [{ id, name, folder_id: null, tracks: [], version: 1 }],
} satisfies Partial<Snapshot>;
describe('journal insertion boundaries', () => {
  it.each([
    'picture',
    'journal',
    'map',
    'character',
    'board',
    'asset',
    'audio',
    'playlist',
  ] as const)('inserts %s at the text cursor and closes the picker', async (kind) => {
    mockConvertFileSrc('linux');
    const f = setupJournal(
      'gm',
      { ...entry, markdown: 'before|after' },
      {
        snapshot: {
          ...targets,
          assets: [{ ...asset, usage: kind === 'audio' ? 'audio' : 'token' }],
        },
      },
    );
    const input = await screen.findByRole('textbox', { name: 'Entry text (Markdown)' });
    if (!(input instanceof HTMLTextAreaElement)) throw Error('missing textarea');
    input.focus();
    input.setSelectionRange(6, 7);
    await userEvent.click(
      screen.getByRole('button', { name: kind === 'picture' ? 'Picture…' : 'Link…' }),
    );
    const dialog = screen.getByRole('dialog');
    const kinds = {
      journal: 'Journal',
      map: 'Maps',
      character: 'Characters',
      board: 'Boards',
      asset: 'Pictures',
      audio: 'Music and sounds',
      playlist: 'Playlists',
    };
    if (kind !== 'picture') {
      const buttons = within(dialog).getAllByRole('button');
      const target = buttons.find(
        (b) => b.getAttribute('aria-pressed') !== null && b.textContent === kinds[kind],
      );
      if (!target) throw Error('kind button missing: ' + kind);
      await userEvent.click(target);
    }
    await userEvent.dblClick(await within(dialog).findByRole('option'));
    const text =
      kind === 'picture'
        ? `![Raw\\ name](asset:${id})`
        : kind === 'asset'
          ? `![Raw name.png](asset:${id})`
          : kind === 'audio'
            ? `[Raw name.png](asset:${id})`
            : kind === 'playlist'
              ? `[Raw name.png](playlist:${id})`
              : `[Raw name.png](${kind}:${id})`;
    expect(input).toHaveValue('before' + text + 'after');
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(f.sent).toHaveLength(0);
  });
  it('inserts a compendium link into text through the editor ref', async () => {
    setupJournal('gm', { ...entry, markdown: '' });
    const input = await screen.findByRole('textbox', { name: 'Entry text (Markdown)' });
    await userEvent.click(screen.getByRole('button', { name: 'Compendium link' }));
    await userEvent.selectOptions(
      await screen.findByRole('combobox', { name: 'journal.linkTargets.compendium' }),
      'rules/lore',
    );
    await userEvent.click(await screen.findByRole('button', { name: 'Zeus' }));
    expect(input).toHaveValue('[Zeus](compendium:rules/lore/god)');
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });
  it('puts a compendium link in the active table cell and consumes it once', async () => {
    const f = setupJournal('gm', {
      ...entry,
      markdown: '',
      table: {
        columns: [
          { name: 'A', width: 140 },
          { name: 'B', width: 140 },
        ],
        rows: [['Left', 'Right']],
      },
    });
    await userEvent.click(await screen.findByRole('gridcell', { name: 'Right' }));
    await userEvent.click(screen.getByRole('button', { name: 'Compendium link' }));
    await userEvent.selectOptions(
      await screen.findByRole('combobox', { name: 'journal.linkTargets.compendium' }),
      'rules/lore',
    );
    await userEvent.click(await screen.findByRole('button', { name: 'Zeus' }));
    await waitFor(() => {
      expect(screen.getByRole('gridcell', { name: 'Zeus' })).toHaveAttribute('aria-colindex', '2');
    });
    expect(screen.getByRole('gridcell', { name: 'Left' })).toBeInTheDocument();
    const grid = screen.getByRole('grid', { name: 'Table cells' });
    fireEvent.keyDown(grid, { key: 'ArrowLeft' });
    expect(screen.getByRole('gridcell', { name: 'Left' })).toHaveAttribute('aria-selected', 'true');
    expect(f.sent).toHaveLength(0);
  });
  it('cancels an open picker without editing or sending a request', async () => {
    const f = setupJournal('gm');
    const input = await screen.findByRole('textbox', { name: 'Entry text (Markdown)' });
    await userEvent.click(screen.getByRole('button', { name: 'Link…' }));
    await userEvent.keyboard('{Escape}');
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(input).toHaveValue(entry.markdown);
    expect(f.sent).toHaveLength(0);
  });
});
