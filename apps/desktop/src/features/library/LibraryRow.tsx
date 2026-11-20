import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { assetUrl } from '@/shared/ipc/client';
import { Icon } from '@/shared/ui/Icon';
import { IconButton } from '@/shared/ui/IconButton';
import { assetLabel, folderKey, type FolderTarget, type LibraryRow as Row } from './tree';
import { itemKey, rowItem, sameItem } from './libraryItems';
import { NameInput } from './NameInput';
import type { LibraryTree } from './useLibraryTree';
import type { LibraryCommands } from './useLibraryCommands';
import type { LibraryDragDrop } from './useLibraryDragDrop';
import type { LibraryMenu } from './useLibraryMenu';
import type { LibraryPreview } from './useLibraryPreview';

interface Props {
  row: Row;
  tree: LibraryTree;
  commands: LibraryCommands;
  drag: LibraryDragDrop;
  menus: LibraryMenu;
  preview: LibraryPreview;
}

/** One treeitem shell gives folders, entries, assets and playlists identical navigation,
 * selection and rename semantics. Only their content and drop targets differ. */
export function LibraryRow({ row, tree, commands, drag, menus, preview }: Props) {
  const { t } = useTranslation();
  const { treeId, current, isGm, openId, setSelected, toggleRow } = tree;
  const { pending, busy, renaming, finishCreate, canRename, setRenaming, finishRename, openItem } =
    commands;
  const style = { '--depth': row.depth } as CSSProperties;
  if (row.kind === 'new') {
    const type = pending?.type ?? 'journalFolder';
    return (
      <li className="nav-row tree-row library-tree-row" role="none" style={style}>
        <span className="tree-chevron-space" />
        <Icon
          name={type === 'table' ? 'table' : type === 'playlist' ? 'playlist' : 'folder'}
          className="row-icon"
        />
        <NameInput
          initial=""
          label={
            type === 'playlist'
              ? t('playlists.new')
              : type === 'libraryFolder'
                ? t('library.folderName')
                : type === 'journalFolder'
                  ? t('journal.folderName')
                  : t('journal.entryName')
          }
          onDone={finishCreate}
        />
      </li>
    );
  }
  const item = rowItem(row);
  if (!item) return null;
  const key = itemKey(item);
  const folder = row.kind === 'journalFolder' || row.kind === 'libraryFolder' ? row : null;
  const playlist = row.kind === 'playlist' ? row.playlist : null;
  const isRenaming = sameItem(item, renaming);
  const draggable = playlist === null && isGm && !busy && !isRenaming;
  const target: FolderTarget | null =
    row.kind === 'journalFolder'
      ? { kind: 'journal', id: row.folder.id }
      : row.kind === 'libraryFolder'
        ? { kind: 'library', id: row.folder.id }
        : row.kind === 'entry' && row.entry.folder_id
          ? { kind: 'journal', id: row.entry.folder_id }
          : row.kind === 'asset' && row.asset.folder_id
            ? { kind: 'library', id: row.asset.folder_id }
            : null;
  const dropKey = folder && target ? folderKey(target) : key;
  const initial =
    row.kind === 'entry'
      ? row.entry.title
      : row.kind === 'asset'
        ? (row.asset.original_name ?? '')
        : row.kind === 'playlist'
          ? row.playlist.name
          : row.folder.name;
  const name = row.kind === 'asset' ? assetLabel(row.asset) : initial;
  const renameLabel =
    row.kind === 'asset'
      ? t('library.renameAsset')
      : row.kind === 'playlist'
        ? t('playlists.rename', { name: row.playlist.name })
        : t('journal.rename');
  return (
    <li
      id={`${treeId}-${key}`}
      role="treeitem"
      aria-level={row.depth + 1}
      aria-expanded={folder?.expanded}
      aria-selected={sameItem(item, current)}
      aria-current={row.kind === 'entry' ? row.entry.id === openId : undefined}
      className="nav-row tree-row library-tree-row"
      style={style}
      data-drop={drag.dropKey === dropKey}
      draggable={draggable}
      onDragStart={(event) => {
        if (draggable) drag.startDrag(event, item);
      }}
      onDragEnd={drag.finishDrag}
      onDragOver={(event) => {
        if (playlist) drag.onPlaylistDragOver(event, playlist);
        else drag.onRowDragOver(event, target, dropKey);
      }}
      onDragLeave={(event) => {
        drag.onDragLeave(event, dropKey);
      }}
      onDrop={(event) => {
        if (playlist) drag.onPlaylistDrop(event, playlist);
        else drag.onRowDrop(event, target);
      }}
      onClick={() => {
        setSelected(item);
        if (folder) toggleRow(row);
        if (row.kind !== 'journalFolder') openItem(item);
      }}
      onDoubleClick={() => {
        if (canRename(item) && !busy) setRenaming(item);
      }}
      onContextMenu={(event) => {
        menus.openMenu(event, item);
      }}
    >
      {folder ? (
        <>
          <Icon name="chevron" className="tree-chevron" />
          <Icon name={folder.expanded ? 'folderOpen' : 'folder'} className="row-icon" />
        </>
      ) : (
        <>
          <span className="tree-chevron-space" />
          {row.kind === 'entry' ? (
            <span title={t(`journal.visibility.${row.entry.visibility}`)} className="row-icon-box">
              <Icon
                name={
                  row.entry.visibility === 'gm'
                    ? 'lock'
                    : row.entry.kind === 'table'
                      ? 'table'
                      : 'book'
                }
                className="row-icon"
              />
            </span>
          ) : row.kind === 'asset' ? (
            row.asset.usage !== 'audio' ? (
              <img
                className="library-tree-thumb"
                src={assetUrl(row.asset.thumbnail_sha256)}
                alt=""
                onMouseEnter={(event) => {
                  preview.show(row.asset, event);
                }}
                onMouseLeave={preview.leave}
              />
            ) : (
              <Icon name="music" className="row-icon" />
            )
          ) : (
            <Icon name="playlist" className="row-icon" />
          )}
        </>
      )}
      {isRenaming ? (
        <NameInput
          initial={initial}
          label={renameLabel}
          onDone={(name) => {
            finishRename(item, name);
          }}
        />
      ) : (
        <span
          className="row-name"
          title={row.kind === 'asset' ? (row.asset.original_name ?? undefined) : name}
        >
          {name}
        </span>
      )}
      {row.kind === 'asset' && (
        <span
          className="library-row-actions"
          onClick={(event) => {
            event.stopPropagation();
          }}
        >
          <IconButton
            icon="more"
            label={t('library.assetActions', { name })}
            onClick={(event) => {
              const rect = event.currentTarget.getBoundingClientRect();
              menus.setMenu({ x: rect.right, y: rect.bottom, item });
            }}
          />
        </span>
      )}
      {playlist && (
        <span className="muted playlist-track-count">
          {t('playlists.tracksCount', { count: playlist.tracks.length })}
        </span>
      )}
    </li>
  );
}
