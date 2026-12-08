import { hall, id, mountMedia, tavern } from './mediaFolderTestSetup';
import { act, fireEvent, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { MediaFolderView } from './MediaFolderView';
import type { LibraryFolderDto } from '@/shared/ipc/client';

const folder: LibraryFolderDto = {
  id: id(70),
  library: 'images',
  name: 'Rooms',
  parent: null,
  version: 3,
};
async function open(label: string, command: string) {
  fireEvent.contextMenu(await screen.findByRole('option', { name: label }));
  await userEvent.click(screen.getByRole('menuitem', { name: command }));
}
describe('media command state', () => {
  it.each(['file', 'folder', 'playlist'] as const)(
    'keeps the captured %s target/version when snapshot changes',
    async (kind) => {
      const library = kind === 'playlist' ? 'audio' : 'images';
      const f = mountMedia(<MediaFolderView library={library} folderId={null} />, {
        folders: [folder],
        playlists: [tavern],
      });
      await open(
        kind === 'file' ? 'Great hall.png' : kind === 'folder' ? '▸ Rooms' : 'Tavern',
        kind === 'file'
          ? 'Rename file'
          : kind === 'folder'
            ? 'Rename “Rooms”'
            : 'Rename playlist "Tavern"',
      );
      const input = screen.getByRole('textbox');
      await userEvent.clear(input);
      await userEvent.type(input, '  Draft  ');
      act(() => {
        f.replaceSnapshot({
          ...f.snapshot(),
          assets: [{ ...hall, original_name: 'Latest', version: 99 }],
          library_folders: [{ ...folder, name: 'Latest', version: 99 }],
          playlists: [
            { ...tavern, name: 'Latest', version: 99, tracks: [...tavern.tracks].reverse() },
          ],
        });
      });
      await screen.findByRole('option', { name: kind === 'folder' ? '▸ Latest' : 'Latest' });
      expect(screen.getByRole('textbox')).toBe(input);
      expect(input).toHaveValue('  Draft  ');
      await userEvent.click(screen.getByRole('button', { name: 'Save' }));
      await waitFor(() => {
        expect(f.sent).toHaveLength(1);
      });
      expect(f.sent[0]?.expected_version).toBe(kind === 'file' ? 1 : kind === 'folder' ? 3 : 7);
      expect(f.sent[0]?.intent).toEqual(
        kind === 'playlist'
          ? { kind: 'update_playlist', id: tavern.id, name: 'Draft', tracks: tavern.tracks }
          : {
              kind: kind === 'file' ? 'rename_asset' : 'rename_library_folder',
              id: kind === 'file' ? hall.id : folder.id,
              name: 'Draft',
            },
      );
      await waitFor(() => {
        expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
      });
    },
  );
  it('keeps an unchanged rename as an explicit versioned request', async () => {
    const f = mountMedia(<MediaFolderView library="images" folderId={null} />);
    await open('Great hall.png', 'Rename file');
    await userEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]).toMatchObject({
      expected_version: 1,
      intent: { kind: 'rename_asset', name: 'Great hall.png' },
    });
  });
  it('keeps rename errors open, resets them on begin, and supports Escape and Cancel', async () => {
    const f = mountMedia(<MediaFolderView library="images" folderId={null} />);
    f.respondWith(() => ({ status: 'rejected', reason: { code: 'forbidden' } }));
    await open('Great hall.png', 'Rename file');
    await userEvent.click(screen.getByRole('button', { name: 'Save' }));
    await screen.findByRole('alert');
    expect(screen.getByRole('dialog')).toBeInTheDocument();
    await userEvent.keyboard('{Escape}');
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    await open('Great hall.png', 'Rename file');
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(f.sent).toHaveLength(1);
  });
  it('blocks duplicate save, Escape and Cancel until pending rename is accepted', async () => {
    const f = mountMedia(<MediaFolderView library="images" folderId={null} />);
    let complete: (value: unknown) => void = () => {};
    f.respondWith(
      () =>
        new Promise((resolve) => {
          complete = resolve;
        }),
    );
    await open('Great hall.png', 'Rename file');
    await userEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled();
    });
    expect(screen.getByRole('button', { name: 'Cancel' })).toBeDisabled();
    fireEvent.submit(screen.getByRole('dialog'));
    await userEvent.keyboard('{Escape}');
    expect(screen.getByRole('dialog')).toBeInTheDocument();
    expect(f.sent).toHaveLength(1);
    act(() => {
      complete({ status: 'accepted', seq: 2 });
    });
    await waitFor(() => {
      expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    });
  });
  it('retains the draft and original create parent across a folder change', async () => {
    const f = mountMedia(<MediaFolderView library="images" folderId={null} />, {
      folders: [folder],
    });
    fireEvent.contextMenu(await screen.findByRole('listbox'));
    await userEvent.click(screen.getByRole('menuitem', { name: 'New folder' }));
    const field = screen.getByRole('textbox');
    expect(field).toHaveFocus();
    expect(field).toBeRequired();
    expect(field).toHaveAttribute('maxlength', '255');
    expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled();
    await userEvent.type(field, '   ');
    expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled();
    await userEvent.clear(field);
    await userEvent.type(field, '  New  ');
    f.renderNode(<MediaFolderView library="images" folderId={folder.id} />);
    expect(screen.getByRole('textbox')).toBe(field);
    expect(field).toHaveValue('  New  ');
    await userEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]?.expected_version).toBeNull();
    expect(f.sent[0]?.intent).toMatchObject({
      kind: 'create_library_folder',
      parent: null,
      name: 'New',
    });
  });
  it('creates in the context folder and moves a file back to root', async () => {
    const f = mountMedia(<MediaFolderView library="images" folderId={null} />, {
      folders: [folder],
    });
    await open('▸ Rooms', 'New folder');
    await userEvent.type(screen.getByRole('textbox'), 'Child');
    await userEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]?.intent).toMatchObject({ kind: 'create_library_folder', parent: folder.id });
    await open('Great hall.png', 'Move to folder…');
    await userEvent.selectOptions(screen.getByRole('combobox'), '');
    await userEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => {
      expect(f.sent).toHaveLength(2);
    });
    expect(f.sent[1]).toMatchObject({
      expected_version: 1,
      intent: { kind: 'move_asset', folder_id: null },
    });
  });
  it('uses the selected preview as the context target without bubbling to background', async () => {
    const f = mountMedia(<MediaFolderView library="images" folderId={null} />);
    await userEvent.click(await screen.findByRole('option', { name: 'Great hall.png' }));
    const image = await screen.findByRole('img', { name: 'Great hall.png' });
    fireEvent.contextMenu(image, { clientX: 50, clientY: 70 });
    const menu = screen.getByRole('menu');
    expect(menu).toHaveStyle({ left: '50px', top: '70px' });
    expect(screen.getAllByRole('menuitem').map((e) => e.textContent)).toEqual([
      'Show to players',
      'Open',
      'Rename file',
      'Move to folder…',
    ]);
    await userEvent.click(screen.getByRole('menuitem', { name: 'Rename file' }));
    await userEvent.type(screen.getByRole('textbox'), ' changed');
    await userEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => {
      expect(f.sent).toHaveLength(1);
    });
    expect(f.sent[0]?.intent).toMatchObject({ id: hall.id });
  });
});
