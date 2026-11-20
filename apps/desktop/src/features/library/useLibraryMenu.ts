import { useState, type MouseEvent as ReactMouseEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { playSharedPlaylist } from '@/shared/game/playlistPlayback';
import { useToast } from '@/shared/ui/Toast';
import type { MenuItem } from '@/shared/ui/Menu';
import { assetLabel } from './tree';
import { journalKey, type Item } from './libraryItems';
import type { LibraryTree } from './useLibraryTree';
import type { LibraryCommands } from './useLibraryCommands';
import { createMediaMenus } from './mediaMenus';

export function useLibraryMenu(tree: LibraryTree, commands: LibraryCommands) {
  const { t } = useTranslation();
  const showToast = useToast((state) => state.show);
  const {
    model,
    isGm,
    canImport,
    expanded,
    toggle,
    expandAll,
    collapseAll,
    setSelected,
    openJournal,
    openMedia,
  } = tree;
  const {
    busy,
    importing,
    importImages,
    importAudio,
    startCreate,
    startLibraryFolder,
    canRename,
    setRenaming,
    setMoving,
    setMoveFolder,
    setConfirm,
    updateAccess,
    openItem,
    setPlayError,
  } = commands;
  const [menu, setMenu] = useState<{
    x: number;
    y: number;
    item: Item | null;
  } | null>(null);
  const { pictureItems, soundItems } = createMediaMenus(tree, commands, t, showToast);
  const menuName = (item: Item): string => {
    switch (item.kind) {
      case 'journalFolder':
        return model.journalFolders.get(item.id)?.name ?? '';
      case 'libraryFolder':
        return model.libraryFolders.get(item.id)?.name ?? '';
      case 'entry':
        return model.entryById.get(item.id)?.title ?? '';
      case 'asset': {
        const asset = model.assetById.get(item.id);
        return asset ? assetLabel(asset) : '';
      }
      case 'playlist':
        return model.playlistById.get(item.id)?.name ?? '';
    }
  };

  const openMenu = (event: ReactMouseEvent, item: Item | null) => {
    if ((event.target as HTMLElement).closest('input, textarea, select')) return;
    event.preventDefault();
    event.stopPropagation();
    if (item) setSelected(item);
    setMenu({ x: event.clientX, y: event.clientY, item });
  };

  const createItems = (parent: string | null): MenuItem[] =>
    isGm
      ? [
          {
            label: t('journal.add'),
            disabled: busy,
            onSelect: () => {
              startCreate('entry', parent);
            },
          },
          {
            label: t('journal.addTable'),
            disabled: busy,
            onSelect: () => {
              startCreate('table', parent);
            },
          },
          {
            label: t('journal.addFolder'),
            disabled: busy,
            onSelect: () => {
              startCreate('journalFolder', parent);
            },
          },
        ]
      : [];

  const backgroundItems = (): (MenuItem | 'separator')[] => {
    const items: (MenuItem | 'separator')[] = [...createItems(null)];
    if (isGm) {
      items.push(
        'separator',
        {
          label: t('library.addPictureFolder'),
          disabled: busy,
          onSelect: () => {
            startLibraryFolder('images', null);
          },
        },
        {
          label: t('library.addAudioFolder'),
          disabled: busy,
          onSelect: () => {
            startLibraryFolder('audio', null);
          },
        },
      );
    }
    if (isGm) {
      items.push('separator', {
        label: t('media.openLibrary', { defaultValue: 'Open pictures' }),
        onSelect: () => {
          openMedia('images', null);
        },
      });
      items.push({
        label: t('audio.openLibrary', { defaultValue: 'Open music' }),
        onSelect: () => {
          openMedia('audio', null);
        },
      });
    }
    if (canImport) {
      items.push({
        label: t('images.import'),
        disabled: importing,
        onSelect: () => {
          importImages.mutate();
        },
      });
      items.push({
        label: t('audio.import'),
        disabled: importing,
        onSelect: () => {
          importAudio.mutate();
        },
      });
    }
    if (items.length > 0) items.push('separator');
    items.push(
      { label: t('context.expandAll'), onSelect: expandAll },
      { label: t('journal.collapseAll'), onSelect: collapseAll },
    );
    return items;
  };

  const menuItems = (item: Item | null): (MenuItem | 'separator')[] => {
    if (item === null) return backgroundItems();
    const items: (MenuItem | 'separator')[] = [];
    if (item.kind === 'journalFolder') {
      const folder = model.journalFolders.get(item.id);
      if (!folder) return backgroundItems();
      const key = journalKey(folder.id);
      items.push({
        label: expanded.has(key) ? t('context.collapse') : t('context.expand'),
        onSelect: () => {
          toggle(key);
        },
      });
      items.push(...createItems(folder.id));
      if (canRename(item)) {
        items.push({
          label: t('journal.rename'),
          disabled: busy,
          onSelect: () => {
            setRenaming(item);
          },
        });
      }
      if (isGm) {
        items.push(
          {
            label: t('context.moveTo'),
            disabled: busy,
            onSelect: () => {
              setMoving(item);
              setMoveFolder(model.journalFolders.get(item.id)?.parent ?? '');
            },
          },
          {
            label: t('journal.delete'),
            disabled: busy,
            onSelect: () => {
              setConfirm({ kind: 'journal', item });
            },
          },
        );
      }
    } else if (item.kind === 'entry') {
      const entry = model.entryById.get(item.id);
      if (!entry) return backgroundItems();
      items.push({
        label: t('context.open'),
        onSelect: () => {
          openJournal(entry.id);
        },
      });
      if (isGm) {
        items.push(
          {
            label:
              entry.visibility === 'players' ? t('context.hidePlayers') : t('context.showPlayers'),
            disabled: busy,
            onSelect: () => {
              updateAccess(entry.id, {
                visibility: entry.visibility === 'players' ? 'gm' : 'players',
              });
            },
          },
          {
            label: entry.players_can_edit
              ? t('journal.disallowPlayerEditing')
              : t('journal.playersCanEdit'),
            disabled: busy,
            onSelect: () => {
              updateAccess(entry.id, {
                players_can_edit: !entry.players_can_edit,
              });
            },
          },
        );
      }
      items.push(...createItems(entry.folder_id));
      if (canRename(item)) {
        items.push({
          label: t('journal.rename'),
          disabled: busy,
          onSelect: () => {
            setRenaming(item);
          },
        });
      }
      if (isGm) {
        items.push(
          {
            label: t('context.moveTo'),
            disabled: busy,
            onSelect: () => {
              setMoving(item);
              setMoveFolder(entry.folder_id ?? '');
            },
          },
          {
            label: t('journal.delete'),
            disabled: busy,
            onSelect: () => {
              setConfirm({ kind: 'journal', item });
            },
          },
        );
      }
    } else if (item.kind === 'libraryFolder') {
      const folder = model.libraryFolders.get(item.id);
      if (!folder) return backgroundItems();
      items.push({
        label: t('media.open'),
        onSelect: () => {
          openItem(item);
        },
      });
      if (isGm) {
        items.push({
          label: t('library.addFolder'),
          disabled: busy,
          onSelect: () => {
            startLibraryFolder(folder.library, folder.id);
          },
        });
      }
      if (canImport) {
        items.push(
          {
            label: t('images.import'),
            disabled: importing,
            onSelect: () => {
              importImages.mutate();
            },
          },
          {
            label: t('audio.import'),
            disabled: importing,
            onSelect: () => {
              importAudio.mutate();
            },
          },
        );
      }
      if (isGm) {
        items.push(
          {
            label: t('library.renameFolder', { name: folder.name }),
            disabled: busy,
            onSelect: () => {
              setRenaming(item);
            },
          },
          {
            label: t('library.deleteFolder', { name: folder.name }),
            disabled: busy,
            onSelect: () => {
              setConfirm({ kind: 'libraryFolder', folder });
            },
          },
        );
      }
    } else if (item.kind === 'asset') {
      const asset = model.assetById.get(item.id);
      if (!asset) return backgroundItems();
      items.push({
        label: t('media.open'),
        onSelect: () => {
          openItem(item);
        },
      });
      if (canRename(item)) {
        items.push({
          label: t('library.renameAsset'),
          disabled: busy,
          onSelect: () => {
            setRenaming(item);
          },
        });
      }
      items.push(...(asset.usage === 'audio' ? soundItems(asset) : pictureItems(asset)));
    } else {
      const playlist = model.playlistById.get(item.id);
      if (!playlist) return backgroundItems();
      items.push({
        label: t('media.open'),
        onSelect: () => {
          openItem(item);
        },
      });
      if (isGm) {
        items.push(
          {
            label: t('playlists.playForAll'),
            disabled: playlist.tracks.length === 0,
            onSelect: () => {
              setPlayError(null);
              void playSharedPlaylist(playlist).catch((error: unknown) => {
                setPlayError(error);
              });
            },
          },
          {
            label: t('playlists.rename', { name: playlist.name }),
            disabled: busy,
            onSelect: () => {
              setRenaming(item);
            },
          },
          {
            label: t('playlists.delete', { name: playlist.name }),
            disabled: busy,
            onSelect: () => {
              setConfirm({ kind: 'playlist', playlist });
            },
          },
        );
      }
    }
    if (items.length > 0 && items.at(-1) !== 'separator') {
      items.push('separator', {
        label: t('context.expandAll'),
        onSelect: expandAll,
      });
      items.push({ label: t('journal.collapseAll'), onSelect: collapseAll });
    }
    return items;
  };

  return { menu, setMenu, menuName, menuItems, openMenu };
}
export type LibraryMenu = ReturnType<typeof useLibraryMenu>;
