import type { LibraryFolderDto, PlaylistDto } from '@/shared/ipc/client';
import { folderKey, type LibraryRow } from './tree';

export type Item =
  | { kind: 'journalFolder'; id: string }
  | { kind: 'entry'; id: string }
  | { kind: 'libraryFolder'; id: string }
  | { kind: 'asset'; id: string }
  | { kind: 'playlist'; id: string };

export type Confirmation =
  | { kind: 'journal'; item: Item }
  | { kind: 'libraryFolder'; folder: LibraryFolderDto }
  | { kind: 'playlist'; playlist: PlaylistDto };

const ITEM_PREFIX = {
  journalFolder: 'j',
  entry: 'e',
  libraryFolder: 'l',
  asset: 'a',
  playlist: 'p',
} as const;

export const itemKey = (item: Item) => `${ITEM_PREFIX[item.kind]}:${item.id}`;
export const journalKey = (id: string) => folderKey({ kind: 'journal', id });
export const libraryKey = (id: string) => folderKey({ kind: 'library', id });

/** The row as a selectable item, or `null` for the create-name row. */
export function rowItem(row: LibraryRow): Item | null {
  switch (row.kind) {
    case 'journalFolder':
      return { kind: 'journalFolder', id: row.folder.id };
    case 'libraryFolder':
      return { kind: 'libraryFolder', id: row.folder.id };
    case 'entry':
      return { kind: 'entry', id: row.entry.id };
    case 'asset':
      return { kind: 'asset', id: row.asset.id };
    case 'playlist':
      return { kind: 'playlist', id: row.playlist.id };
    case 'new':
      return null;
  }
}

export const rowKey = (row: LibraryRow) => {
  const item = rowItem(row);
  return item ? itemKey(item) : 'new';
};

export const sameItem = (a: Item | null, b: Item | null) =>
  a !== null && b !== null && a.kind === b.kind && a.id === b.id;
