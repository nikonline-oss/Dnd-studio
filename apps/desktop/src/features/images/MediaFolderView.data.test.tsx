import { audio, hall, id, mountMedia, tavern } from './mediaFolderTestSetup';
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { MediaFolderView } from './MediaFolderView';
import { useSelection } from '@/shared/state/selection';
import type { LibraryFolderDto } from '@/shared/ipc/client';

const folder: LibraryFolderDto = {
  id: id(70),
  library: 'images',
  name: 'Rooms',
  parent: null,
  version: 3,
};
describe('media folder data and preview', () => {
  it('keeps folder order, lexical file sorting, null folders and twelve-character name fallback', async () => {
    mountMedia(<MediaFolderView library="images" folderId={null} />, {
      folders: [{ ...folder, id: id(71), name: 'Z' }, folder],
      assets: [
        { ...hall, id: id(51), original_name: '10.png', folder_id: null },
        { ...hall, id: id(52), original_name: '2.png' },
        { ...hall, original_name: null },
        audio(1, 'excluded.ogg'),
        { ...hall, id: id(53), original_name: 'Nested', folder_id: folder.id },
      ],
    });
    await screen.findByRole('option', { name: '10.png' });
    expect(screen.getAllByRole('option').map((e) => e.textContent)).toEqual([
      '▸ Z',
      '▸ Rooms',
      'aaaaaaaaaaaa',
      '10.png',
      '2.png',
    ]);
  });
  it.each(['player', 'spectator'] as const)(
    'keeps %s menus read-only for files, folders, playlists and background',
    async (role) => {
      mountMedia(<MediaFolderView library="audio" folderId={null} />, {
        role,
        folders: [{ ...folder, library: 'audio' }],
        playlists: [tavern],
        assets: [audio(1, 'Song')],
      });
      for (const name of ['▸ Rooms', 'Tavern', 'Song']) {
        fireEvent.contextMenu(await screen.findByRole('option', { name }));
        expect(screen.getAllByRole('menuitem').map((e) => e.textContent)).toEqual(['Open']);
        await userEvent.keyboard('{Escape}');
      }
      fireEvent.contextMenu(screen.getByRole('listbox'));
      expect(screen.queryByRole('menu')).not.toBeInTheDocument();
    },
  );
  it('opens folders, files and Up using the shared selection keys', async () => {
    const f = mountMedia(<MediaFolderView library="images" folderId={null} />, {
      folders: [folder],
      assets: [{ ...hall, folder_id: folder.id }],
    });
    await userEvent.click(await screen.findByRole('option', { name: '▸ Rooms' }));
    expect(useSelection.getState().active).toEqual({ kind: 'images', id: folder.id });
    f.renderNode(<MediaFolderView library="images" folderId={folder.id} />);
    await userEvent.click(await screen.findByRole('option', { name: 'Great hall.png' }));
    expect(useSelection.getState().mediaSelection['images:' + folder.id]).toBe(hall.id);
    expect(screen.getByRole('option', { name: 'Great hall.png' })).toHaveAttribute(
      'aria-selected',
      'true',
    );
    await userEvent.click(screen.getByRole('button', { name: 'Parent folder' }));
    expect(useSelection.getState().active).toEqual({ kind: 'images', id: 'root' });
  });
  it('renders map tiles with their image geometry and falls back to thumbnail without display', async () => {
    const tiled = {
      ...hall,
      usage: 'map' as const,
      display_sha256: null,
      tiles: [{ x: 400, y: 300, width: 400, height: 300, sha256: 'd'.repeat(64) }],
    };
    useSelection.getState().openMedia('images', null, hall.id);
    const f = mountMedia(<MediaFolderView library="images" folderId={null} />, { assets: [tiled] });
    const image = await screen.findByRole('img', { name: 'Great hall.png' });
    expect(image).toHaveClass('media-tiled-image');
    expect(image).toHaveStyle({ aspectRatio: '800 / 600' });
    const tile = image.querySelector('img');
    expect(tile).toHaveAttribute('src', 'asset://' + 'd'.repeat(64));
    expect(tile).toHaveStyle({ left: '50%', top: '50%', width: '50%', height: '50%' });
    act(() => {
      f.replaceSnapshot({ ...f.snapshot(), assets: [{ ...hall, display_sha256: null }] });
    });
    await waitFor(() => {
      expect(screen.getByRole('img', { name: 'Great hall.png' })).toHaveClass('media-full-image');
    });
    expect(screen.getByRole('img', { name: 'Great hall.png' })).toHaveAttribute(
      'src',
      'asset://' + hall.thumbnail_sha256,
    );
  });
  it('preserves a session player draft for the same asset and resets it for another asset', async () => {
    const f = mountMedia(<MediaFolderView library="audio" folderId={null} />, {
      assets: [audio(1, 'A'), audio(2, 'B')],
    });
    await userEvent.click(await screen.findByRole('option', { name: 'A' }));
    const volume = screen.getByRole('slider', { name: 'Session volume' });
    fireEvent.change(volume, { target: { value: '30' } });
    act(() => {
      f.replaceSnapshot({ ...f.snapshot(), assets: [audio(1, 'A renamed'), audio(2, 'B')] });
    });
    await screen.findByRole('option', { name: 'A renamed' });
    expect(screen.getByRole('slider', { name: 'Session volume' })).toBe(volume);
    expect(volume).toHaveValue('30');
    await userEvent.click(screen.getByRole('option', { name: 'B' }));
    expect(screen.getByRole('slider', { name: 'Session volume' })).not.toBe(volume);
    expect(screen.getByRole('slider', { name: 'Session volume' })).toHaveValue('80');
  });
  it('keeps a playlist preview for the same id and remounts when selection changes', async () => {
    const f = mountMedia(<MediaFolderView library="audio" folderId={null} />, {
      assets: [],
      playlists: [tavern, { ...tavern, id: id(41), name: 'Other' }],
    });
    await userEvent.click(await screen.findByRole('option', { name: 'Tavern' }));
    const preview = screen.getByRole('region', { name: 'Tavern' });
    act(() => {
      f.replaceSnapshot({
        ...f.snapshot(),
        playlists: [
          { ...tavern, name: 'Renamed' },
          { ...tavern, id: id(41), name: 'Other' },
        ],
      });
    });
    expect(await screen.findByRole('region', { name: 'Renamed' })).toBe(preview);
    await userEvent.click(screen.getByRole('option', { name: 'Other' }));
    expect(screen.getByRole('region', { name: 'Other' })).not.toBe(preview);
  });
  it('preserves move destination order and safe paths for missing parents and cycles', async () => {
    const f = mountMedia(<MediaFolderView library="images" folderId={null} />, {
      folders: [
        { ...folder, id: id(71), name: 'Z', parent: id(72) },
        { ...folder, id: id(72), name: 'A', parent: id(71) },
        { ...folder, id: id(73), name: 'Orphan', parent: id(99) },
        { ...folder, id: id(74), name: 'Audio', library: 'audio' },
      ],
    });
    fireEvent.contextMenu(await screen.findByRole('option', { name: 'Great hall.png' }));
    await userEvent.click(screen.getByRole('menuitem', { name: 'Move to folder…' }));
    const choices = within(screen.getByRole('combobox')).getAllByRole('option');
    expect(choices.map((e) => e.textContent)).toEqual(['Library', 'A / Z', 'Z / A', 'Orphan']);
    expect(f.sent).toHaveLength(0);
  });
  it('excludes descendants at every depth and counts nested assets in confirmation', async () => {
    const child = { ...folder, id: id(71), name: 'Child', parent: folder.id };
    mountMedia(<MediaFolderView library="images" folderId={null} />, {
      folders: [{ ...folder, id: id(72), parent: child.id }, child, folder],
      assets: [{ ...hall, folder_id: id(72) }],
    });
    fireEvent.contextMenu(await screen.findByRole('option', { name: '▸ Rooms' }));
    await userEvent.click(screen.getByRole('menuitem', { name: 'Move to folder…' }));
    expect(within(screen.getByRole('combobox')).getAllByRole('option')).toHaveLength(1);
    await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    fireEvent.contextMenu(screen.getByRole('option', { name: '▸ Rooms' }));
    await userEvent.click(screen.getByRole('menuitem', { name: 'Delete “Rooms”' }));
    expect(screen.getByRole('alertdialog')).toHaveTextContent(
      'Its 1 files will move to the library root.',
    );
    expect(screen.getByRole('button', { name: 'Cancel' })).toHaveFocus();
  });
});
