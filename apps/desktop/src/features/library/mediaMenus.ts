import type { TFunction } from 'i18next';
import type { AssetDto, Library } from '@/shared/ipc/client';
import { uuidv7 } from '@/shared/ipc/uuid';
import type { MenuItem } from '@/shared/ui/Menu';
import type { LibraryTree } from './useLibraryTree';
import type { LibraryCommands } from './useLibraryCommands';
import { pictureMarkdown } from './mediaHelpers';

export function createMediaMenus(
  tree: LibraryTree,
  commands: LibraryCommands,
  t: TFunction,
  showToast: (message: string) => void,
) {
  const { model, boardId, sounds } = tree;
  const { submit, moveAsset } = commands;
  const folderPath = (id: string): string => {
    const names: string[] = [];
    let folder = model.libraryFolders.get(id);
    while (folder && names.length < 32) {
      names.unshift(folder.name);
      folder = folder.parent ? model.libraryFolders.get(folder.parent) : undefined;
    }
    return names.join(' / ');
  };
  const libraryFoldersOf = (library: Library) =>
    [...model.libraryFolders.values()]
      .filter((folder) => folder.library === library)
      .sort((a, b) => folderPath(a.id).localeCompare(folderPath(b.id)));

  const assetMoveItems = (asset: AssetDto, library: Library): (MenuItem | 'separator')[] => [
    'separator',
    {
      label: t('library.moveAssetRoot'),
      onSelect: () => {
        moveAsset(asset, null);
      },
    },
    ...libraryFoldersOf(library).map((folder) => ({
      label: t('images.moveToFolder', { name: folderPath(folder.id) }),
      checked: asset.folder_id === folder.id,
      onSelect: () => {
        moveAsset(asset, folder.id);
      },
    })),
  ];

  const pictureItems = (asset: AssetDto): (MenuItem | 'separator')[] => [
    {
      // Show one image to the whole table (ADR-0035).
      label: t('presentation.show'),
      disabled: submit.isPending,
      onSelect: () => {
        submit.mutate({ intent: { kind: 'show_image', asset_id: asset.id } });
      },
    },
    {
      label: t('images.toBoard'),
      disabled: boardId === null || submit.isPending,
      onSelect: () => {
        if (boardId === null) return;
        submit.mutate({
          intent: {
            kind: 'create_board_node',
            id: uuidv7(),
            board_id: boardId,
            content: { type: 'image', asset_id: asset.id },
            x: 0,
            y: 0,
            width: 240 * 16,
            height: 180 * 16,
            visibility: 'gm',
          },
        });
      },
    },
    {
      label: t('images.copyForJournal'),
      onSelect: () => {
        void navigator.clipboard.writeText(pictureMarkdown(asset)).then(() => {
          showToast(t('images.copied'));
        });
      },
    },
    ...assetMoveItems(asset, 'images'),
  ];

  const soundItems = (asset: AssetDto): (MenuItem | 'separator')[] => [
    {
      label: t('audio.playOnce'),
      onSelect: () => {
        submit.mutate({
          intent: {
            kind: 'play_sound',
            asset_id: asset.id,
            volume: 80,
            looped: false,
          },
        });
      },
    },
    {
      label: t('audio.playLoop'),
      onSelect: () => {
        submit.mutate({
          intent: {
            kind: 'play_sound',
            asset_id: asset.id,
            volume: 80,
            looped: true,
          },
        });
      },
    },
    ...((sounds ?? []).some((sound) => sound.asset_id === asset.id)
      ? [
          {
            label: t('audio.stop'),
            onSelect: () => {
              submit.mutate({
                intent: { kind: 'stop_sound', asset_id: asset.id },
              });
            },
          },
        ]
      : []),
    ...assetMoveItems(asset, 'audio'),
  ];

  return { pictureItems, soundItems };
}
