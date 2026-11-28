import { audio, tavern, id, mountMedia } from './mediaFolderTestSetup';
import { fireEvent, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { MediaFolderView } from './MediaFolderView';
import type { AssetDto, PlaylistDto, LibraryFolderDto, CampaignInfo } from '@/shared/ipc/client';
function setup(
  node: React.ReactNode,
  assets: AssetDto[] = [],
  playlists: PlaylistDto[] = [],
  libraryFolders: LibraryFolderDto[] = [],
  role: CampaignInfo['role'] = 'gm',
) {
  return mountMedia(node, { assets, playlists, folders: libraryFolders, role });
}
describe('playlists in the audio library', () => {
  it('creates a playlist from the folder in one click, tracks ordered by name', async () => {
    const folder: LibraryFolderDto = {
      id: id(70),
      library: 'audio',
      parent: null,
      name: 'Combat',
      version: 1,
    };
    const { sent } = setup(
      <MediaFolderView library="audio" folderId={folder.id} />,
      [audio(2, 'b.ogg', folder.id), audio(1, 'a.ogg', folder.id)],
      [],
      [folder],
    );
    fireEvent.contextMenu(await screen.findByRole('listbox'));
    await userEvent.click(
      await screen.findByRole('menuitem', { name: 'Playlist from this folder' }),
    );
    await waitFor(() => {
      expect(sent[0]?.intent).toMatchObject({
        kind: 'create_playlist',
        name: 'Combat',
        folder_id: folder.id,
        asset_ids: [id(1), id(2)],
      });
    });
  });
  it('creates an empty playlist through the name form', async () => {
    const { sent } = setup(<MediaFolderView library="audio" folderId={null} />);
    fireEvent.contextMenu(await screen.findByRole('listbox'));
    await userEvent.click(await screen.findByRole('menuitem', { name: 'New playlist' }));
    await userEvent.type(screen.getByRole('textbox'), 'Ambient');
    await userEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => {
      expect(sent[0]?.intent).toMatchObject({
        kind: 'create_playlist',
        name: 'Ambient',
        folder_id: null,
        asset_ids: [],
      });
    });
  });
  it('offers no playlist commands to players', async () => {
    setup(<MediaFolderView library="audio" folderId={null} />, [], [tavern], [], 'player');
    fireEvent.contextMenu(await screen.findByRole('option', { name: 'Tavern' }));
    expect(await screen.findByRole('menuitem', { name: 'Open' })).toBeInTheDocument();
    expect(screen.queryByRole('menuitem', { name: /Rename playlist/ })).not.toBeInTheDocument();
    fireEvent.contextMenu(await screen.findByRole('listbox'));
    expect(screen.queryByRole('menuitem', { name: 'New playlist' })).not.toBeInTheDocument();
  });
  it('renames a playlist keeping its tracks and version', async () => {
    const { sent } = setup(<MediaFolderView library="audio" folderId={null} />, [], [tavern]);
    fireEvent.contextMenu(await screen.findByRole('option', { name: 'Tavern' }));
    await userEvent.click(
      await screen.findByRole('menuitem', { name: 'Rename playlist "Tavern"' }),
    );
    const input = screen.getByRole('textbox');
    await userEvent.clear(input);
    await userEvent.type(input, 'Tavern (night)');
    await userEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => {
      expect(sent[0]).toMatchObject({
        expected_version: 7,
        intent: {
          kind: 'update_playlist',
          id: tavern.id,
          name: 'Tavern (night)',
          tracks: tavern.tracks,
        },
      });
    });
  });
  it('moves a playlist into a chosen folder', async () => {
    const folder: LibraryFolderDto = {
      id: id(70),
      library: 'audio',
      parent: null,
      name: 'Combat',
      version: 1,
    };
    const { sent } = setup(
      <MediaFolderView library="audio" folderId={null} />,
      [],
      [tavern],
      [folder],
    );
    fireEvent.contextMenu(await screen.findByRole('option', { name: 'Tavern' }));
    await userEvent.click(await screen.findByRole('menuitem', { name: 'Move to folder…' }));
    await userEvent.selectOptions(screen.getByRole('combobox'), folder.id);
    await userEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => {
      expect(sent[0]).toMatchObject({
        expected_version: 7,
        intent: { kind: 'move_playlist', id: tavern.id, folder_id: folder.id },
      });
    });
  });
  it('deletes a playlist after a confirmation', async () => {
    const { sent } = setup(<MediaFolderView library="audio" folderId={null} />, [], [tavern]);
    fireEvent.contextMenu(await screen.findByRole('option', { name: 'Tavern' }));
    await userEvent.click(
      await screen.findByRole('menuitem', { name: 'Delete playlist "Tavern"' }),
    );
    expect(screen.getByRole('alertdialog')).toHaveTextContent(
      'Delete playlist "Tavern"? The tracks stay in the library.',
    );
    await userEvent.click(screen.getByRole('button', { name: 'Delete' }));
    await waitFor(() => {
      expect(sent[0]).toMatchObject({
        expected_version: 7,
        intent: { kind: 'delete_playlist', id: tavern.id },
      });
    });
  });
  it('opens a playlist with personal playback and the GM transport', async () => {
    setup(<MediaFolderView library="audio" folderId={null} />, [], [tavern]);
    await userEvent.click(await screen.findByRole('option', { name: 'Tavern' }));
    expect(await screen.findByRole('heading', { name: 'Tavern' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Play' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Play for everyone' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Lute' })).toBeInTheDocument();
    // The header and the player's idle line both show the count.
    expect(screen.getAllByText('2 tracks')).toHaveLength(2);
  });
  it('reorders tracks with their version', async () => {
    const { sent } = setup(<MediaFolderView library="audio" folderId={null} />, [], [tavern]);
    await userEvent.click(await screen.findByRole('option', { name: 'Tavern' }));
    const [firstMoveDown] = await screen.findAllByRole('button', { name: 'Move down' });
    if (!firstMoveDown) throw new Error('no move-down button');
    await userEvent.click(firstMoveDown);
    await waitFor(() => {
      expect(sent[0]).toMatchObject({
        expected_version: 7,
        intent: {
          kind: 'update_playlist',
          id: tavern.id,
          tracks: [tavern.tracks[1], tavern.tracks[0]],
        },
      });
    });
  });
  it('removes a track from the list', async () => {
    const { sent } = setup(<MediaFolderView library="audio" folderId={null} />, [], [tavern]);
    await userEvent.click(await screen.findByRole('option', { name: 'Tavern' }));
    await userEvent.click(
      await screen.findByRole('button', { name: 'Remove "Lute" from the playlist' }),
    );
    await waitFor(() => {
      expect(sent[0]).toMatchObject({
        expected_version: 7,
        intent: { kind: 'update_playlist', id: tavern.id, tracks: [tavern.tracks[1]] },
      });
    });
  });
});
