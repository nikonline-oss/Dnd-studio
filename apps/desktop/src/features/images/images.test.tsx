import { hall, id, mountMedia } from './mediaFolderTestSetup';
import { screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { MediaFolderView } from './MediaFolderView';
import type { AssetDto, LibraryFolderDto } from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';
import { Markdown } from '@/shared/ui/Markdown';
function setup(
  node: React.ReactNode,
  asset: AssetDto | AssetDto[] = hall,
  libraryFolders: LibraryFolderDto[] = [],
) {
  return mountMedia(node, {
    assets: Array.isArray(asset) ? asset : [asset],
    folders: libraryFolders,
    extra: {
      boards: [{ id: id(1), name: 'Plot', sort_order: 0, visible_to_players: true, version: 1 }],
    },
  });
}
describe('Media folder view', () => {
  it('shows only files from the chosen folder beside the selected full image', async () => {
    const folder: LibraryFolderDto = {
      id: id(70),
      library: 'images',
      name: 'Rooms',
      parent: null,
      version: 1,
    };
    const filed = { ...hall, folder_id: folder.id };
    useSelection.getState().openMedia('images', folder.id, hall.id);
    setup(
      <MediaFolderView library="images" folderId={folder.id} />,
      [filed, { ...hall, id: id(51), original_name: 'Outside.png' }],
      [folder],
    );
    expect(await screen.findByRole('option', { name: 'Great hall.png' })).toHaveAttribute(
      'aria-selected',
      'true',
    );
    expect(screen.queryByRole('option', { name: 'Outside.png' })).not.toBeInTheDocument();
    expect(await screen.findByRole('img', { name: 'Great hall.png' })).toHaveAttribute(
      'src',
      `asset://${hall.display_sha256}`,
    );
  });
});

describe('pictures in journal text', () => {
  it('renders only the campaign’s own pictures, never a remote image', async () => {
    setup(
      <Markdown
        source={`![Great hall](asset:${hall.id}) and ![remote](https://example.com/x.png)`}
      />,
    );
    const img = await screen.findByRole('img', { name: 'Great hall' });
    expect(img.getAttribute('src')).toContain('b'.repeat(64));
    // A remote picture is never loaded: only its alt text is shown.
    expect(screen.queryByRole('img', { name: 'remote' })).not.toBeInTheDocument();
    expect(screen.getByText('remote')).toBeInTheDocument();
  });
});
