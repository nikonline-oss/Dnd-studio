import { useState, type MouseEvent } from 'react';
import type { TFunction } from 'i18next';
import type { AssetDto, Library, LibraryFolderDto } from '@/shared/ipc/client';
import type { useSubmitIntent } from '@/shared/game/useGame';
import type { MenuItem } from '@/shared/ui/Menu';
import { uuidv7 } from '@/shared/ipc/uuid';
import type { OpenMedia, Target } from './mediaFolderTypes';
import type { MediaFolderCommands } from './useMediaFolderCommands';

export function useMediaFolderMenu() {
  const [menu, setMenu] = useState<{ x: number; y: number; target: Target } | null>(null);
  const context = (event: MouseEvent, target: Target) => {
    event.preventDefault();
    event.stopPropagation();
    setMenu({ x: event.clientX, y: event.clientY, target });
  };
  return { menu, setMenu, context };
}

interface Context {
  menu: ReturnType<typeof useMediaFolderMenu>['menu'];
  library: Library;
  folderId: string | null;
  folder: LibraryFolderDto | undefined;
  isGm: boolean;
  files: AssetDto[];
  openMedia: OpenMedia;
  begin: MediaFolderCommands['begin'];
  submit: ReturnType<typeof useSubmitIntent>;
  t: TFunction;
}

export function mediaFolderMenuItems({
  menu,
  library,
  folderId,
  folder,
  isGm,
  files,
  openMedia,
  begin,
  submit,
  t,
}: Context) {
  const target = menu?.target;
  const items: (MenuItem | 'separator')[] = [];
  if (target) {
    // Show one image to the whole table (ADR-0035); GM only, images library only.
    if (isGm && library === 'images' && 'file' in target) {
      items.push({
        label: t('presentation.show'),
        onSelect: () => {
          submit.mutate({ intent: { kind: 'show_image', asset_id: target.file.id } });
        },
      });
    }
    items.push({
      label: t('media.open', { defaultValue: 'Open' }),
      onSelect: () => {
        if ('file' in target) openMedia(library, target.file.folder_id ?? null, target.file.id);
        else if ('playlist' in target)
          openMedia(library, target.playlist.folder_id ?? null, `playlist:${target.playlist.id}`);
        else openMedia(library, target.folder.id);
      },
    });
    if (isGm) {
      items.push(
        'separator',
        {
          label:
            'file' in target
              ? t('library.renameAsset')
              : 'playlist' in target
                ? t('playlists.rename', { name: target.playlist.name })
                : t('library.renameFolder', { name: target.folder.name }),
          onSelect: () => {
            begin('rename', target);
          },
        },
        {
          label: t('media.moveTo', { defaultValue: 'Move to folder…' }),
          onSelect: () => {
            begin('move', target);
          },
        },
      );
      if ('folder' in target) {
        items.push(
          {
            label: t('media.newFolder', { defaultValue: 'New folder' }),
            onSelect: () => {
              begin('create', null, target.folder.id);
            },
          },
          {
            label: t('library.deleteFolder', { name: target.folder.name }),
            onSelect: () => {
              begin('delete', target);
            },
          },
        );
      } else if ('playlist' in target) {
        items.push({
          label: t('playlists.delete', { name: target.playlist.name }),
          onSelect: () => {
            begin('delete', target);
          },
        });
      }
    }
  } else {
    if (folderId)
      items.push({
        label: t('media.up'),
        onSelect: () => {
          openMedia(library, folder?.parent ?? null);
        },
      });
    if (isGm)
      items.push({
        label: t('media.newFolder', { defaultValue: 'New folder' }),
        onSelect: () => {
          begin('create', null);
        },
      });
    if (isGm && library === 'audio') {
      items.push({
        label: t('playlists.new'),
        onSelect: () => {
          begin('createPlaylist', null);
        },
      });
      if (files.length > 0)
        items.push({
          label: t('playlists.fromFolder'),
          onSelect: () => {
            // One click: every audio file of this folder, by name, as a new playlist.
            submit.mutate({
              intent: {
                kind: 'create_playlist',
                id: uuidv7(),
                name: folder?.name ?? t('playlists.defaultName'),
                folder_id: folderId,
                asset_ids: files.map((f) => f.id),
              },
            });
          },
        });
    }
    if (folder && isGm)
      items.push(
        {
          label: t('library.renameFolder', { name: folder.name }),
          onSelect: () => {
            begin('rename', { folder });
          },
        },
        {
          label: t('media.moveTo', { defaultValue: 'Move to folder…' }),
          onSelect: () => {
            begin('move', { folder });
          },
        },
        {
          label: t('library.deleteFolder', { name: folder.name }),
          onSelect: () => {
            begin('delete', { folder });
          },
        },
      );
  }

  return items;
}
