import { useState } from 'react';
import { useMutation } from '@tanstack/react-query';
import { ipc, type JournalTable, type Library, type PlaylistDto } from '@/shared/ipc/client';
import { useSubmitIntent } from '@/shared/game/useGame';
import { uuidv7 } from '@/shared/ipc/uuid';
import { sameItem, type Item, type Confirmation } from './libraryItems';
import { assetLibrary, type PendingCreate } from './tree';
import type { LibraryTree } from './useLibraryTree';
import { createLibraryMoves } from './libraryMoves';
import { canAppendTrack } from './mediaHelpers';

/** A fresh journal table: three named columns and three empty rows (protocol defaults). */
function newTable(): JournalTable {
  const width = 140;
  return {
    columns: ['A', 'B', 'C'].map((name) => ({ name, width })),
    rows: Array.from({ length: 3 }, () => ['', '', '']),
  };
}

export function useLibraryCommands(tree: LibraryTree) {
  const {
    model,
    isGm,
    campaign,
    selected,
    setSelected,
    treeRef,
    setQuery,
    expandJournalPath,
    expandLibraryPath,
    openJournal,
    openMedia,
  } = tree;
  const submit = useSubmitIntent();
  const [pending, setPending] = useState<PendingCreate | null>(null);
  const [renaming, setRenaming] = useState<Item | null>(null);
  const [confirm, setConfirm] = useState<Confirmation | null>(null);
  const [moving, setMoving] = useState<Item | null>(null);
  const [moveFolder, setMoveFolder] = useState('');
  const [playError, setPlayError] = useState<unknown>(null);
  const importImages = useMutation({ mutationFn: ipc.assetImportImages });
  const importAudio = useMutation({ mutationFn: ipc.assetImportAudio });
  const importing = importImages.isPending || importAudio.isPending;
  const busy = submit.isPending || importing;
  const { moveItem, moveAsset, canDrop } = createLibraryMoves(tree, submit, busy);
  // A pending row lives inside its folder; a search that hides that folder would make the create
  // click do nothing visible. Starting one clears the query, which is what the reader expects.
  const beginCreate = (target: PendingCreate) => {
    if (!isGm || busy) return;
    setRenaming(null);
    setQuery('');
    setPending(target);
    if (target.type === 'libraryFolder') expandLibraryPath(target.parent);
    else if (target.type !== 'playlist') expandJournalPath(target.parent);
  };
  const startCreate = (type: 'entry' | 'table' | 'journalFolder', parent: string | null) => {
    beginCreate({ type, parent });
  };
  const startLibraryFolder = (library: Library, parent: string | null) => {
    beginCreate({ type: 'libraryFolder', parent, library });
  };
  const startPlaylist = () => {
    beginCreate({ type: 'playlist' });
  };

  const finishCreate = (name: string | null) => {
    const target = pending;
    setPending(null);
    treeRef.current?.focus();
    if (target === null || name === null || !isGm || busy) return;
    if (target.type === 'playlist') {
      submit.mutate({
        intent: {
          kind: 'create_playlist',
          id: uuidv7(),
          name,
          folder_id: null,
          asset_ids: [],
        },
      });
      return;
    }
    if (target.type === 'libraryFolder') {
      submit.mutate({
        intent: {
          kind: 'create_library_folder',
          id: uuidv7(),
          library: target.library,
          parent: target.parent,
          name,
        },
      });
      return;
    }
    const id = uuidv7();
    if (target.type === 'journalFolder') {
      submit.mutate(
        {
          intent: {
            kind: 'create_journal_folder',
            id,
            parent: target.parent,
            name,
          },
        },
        {
          onSuccess: () => {
            setSelected({ kind: 'journalFolder', id });
          },
        },
      );
      return;
    }
    submit.mutate(
      {
        intent: {
          kind: 'create_journal_entry',
          id,
          folder_id: target.parent,
          title: name,
          markdown: '',
          visibility: 'gm',
          players_can_edit: false,
          table: target.type === 'table' ? newTable() : null,
        },
      },
      {
        onSuccess: () => {
          setSelected({ kind: 'entry', id });
          openJournal(id);
        },
      },
    );
  };

  const canRename = (item: Item): boolean => {
    if (isGm) return true;
    if (item.kind !== 'entry') return false;
    const entry = model.entryById.get(item.id);
    return campaign?.role === 'player' && entry?.visibility === 'players' && entry.players_can_edit;
  };

  const finishRename = (item: Item, name: string | null) => {
    setRenaming(null);
    treeRef.current?.focus();
    if (name === null || busy) return;
    switch (item.kind) {
      case 'journalFolder': {
        const folder = model.journalFolders.get(item.id);
        if (!folder || folder.name === name) return;
        submit.mutate({
          intent: { kind: 'rename_journal_folder', id: folder.id, name },
          expectedVersion: folder.version,
        });
        return;
      }
      case 'entry': {
        const entry = model.entryById.get(item.id);
        if (!entry || entry.title === name) return;
        submit.mutate({
          intent: {
            kind: 'update_journal_entry',
            id: entry.id,
            title: name,
            markdown: null,
            visibility: null,
            players_can_edit: null,
          },
          expectedVersion: entry.version,
        });
        return;
      }
      case 'libraryFolder': {
        const folder = model.libraryFolders.get(item.id);
        if (!folder || folder.name === name) return;
        submit.mutate({
          intent: { kind: 'rename_library_folder', id: folder.id, name },
          expectedVersion: folder.version,
        });
        return;
      }
      case 'asset': {
        const asset = model.assetById.get(item.id);
        if (!asset) return;
        submit.mutate({
          intent: { kind: 'rename_asset', id: asset.id, name },
          expectedVersion: asset.version,
        });
        return;
      }
      case 'playlist': {
        const playlist = model.playlistById.get(item.id);
        if (!playlist || playlist.name === name) return;
        submit.mutate({
          intent: {
            kind: 'update_playlist',
            id: playlist.id,
            name,
            tracks: playlist.tracks,
          },
          expectedVersion: playlist.version,
        });
        return;
      }
    }
  };

  const confirmationFor = (item: Item): Confirmation | null => {
    switch (item.kind) {
      case 'journalFolder':
      case 'entry':
        return { kind: 'journal', item };
      case 'libraryFolder': {
        const folder = model.libraryFolders.get(item.id);
        return folder ? { kind: 'libraryFolder', folder } : null;
      }
      case 'playlist': {
        const playlist = model.playlistById.get(item.id);
        return playlist ? { kind: 'playlist', playlist } : null;
      }
      case 'asset':
        return null;
    }
  };

  const remove = (target: Confirmation) => {
    setConfirm(null);
    treeRef.current?.focus();
    if (!isGm || busy) return;
    if (target.kind === 'libraryFolder') {
      submit.mutate({
        intent: { kind: 'delete_library_folder', id: target.folder.id },
        expectedVersion: target.folder.version,
      });
      if (selected?.kind === 'libraryFolder' && selected.id === target.folder.id) setSelected(null);
      return;
    }
    if (target.kind === 'playlist') {
      submit.mutate({
        intent: { kind: 'delete_playlist', id: target.playlist.id },
        expectedVersion: target.playlist.version,
      });
      if (selected?.kind === 'playlist' && selected.id === target.playlist.id) setSelected(null);
      return;
    }
    const item = target.item;
    if (item.kind === 'journalFolder') {
      const folder = model.journalFolders.get(item.id);
      if (!folder) return;
      submit.mutate({
        intent: { kind: 'delete_journal_folder', id: folder.id },
        expectedVersion: folder.version,
      });
    } else if (item.kind === 'entry') {
      const entry = model.entryById.get(item.id);
      if (!entry) return;
      submit.mutate({
        intent: { kind: 'delete_journal_entry', id: entry.id },
        expectedVersion: entry.version,
      });
    }
    if (sameItem(selected, item)) setSelected(null);
  };

  /** Dropping an audio asset on a playlist appends it as a copied track. */
  const addToPlaylist = (playlist: PlaylistDto, assetId: string) => {
    const asset = model.assetById.get(assetId);
    if (!asset || !canAppendTrack(playlist, asset)) return;
    submit.mutate({
      intent: {
        kind: 'update_playlist',
        id: playlist.id,
        name: playlist.name,
        tracks: [
          ...playlist.tracks,
          {
            asset_id: asset.id,
            sha256: asset.sha256,
            mime: asset.mime,
            title: asset.original_name ?? asset.sha256.slice(0, 8),
          },
        ],
      },
      expectedVersion: playlist.version,
    });
  };

  const openItem = (item: Item) => {
    switch (item.kind) {
      case 'entry':
        openJournal(item.id);
        return;
      case 'libraryFolder': {
        const folder = model.libraryFolders.get(item.id);
        if (folder) openMedia(folder.library, folder.id);
        return;
      }
      case 'asset': {
        const asset = model.assetById.get(item.id);
        if (asset) openMedia(assetLibrary(asset), asset.folder_id ?? null, asset.id);
        return;
      }
      case 'playlist': {
        const playlist = model.playlistById.get(item.id);
        if (playlist) openMedia('audio', playlist.folder_id ?? null, `playlist:${playlist.id}`);
        return;
      }
      case 'journalFolder':
        return;
    }
  };

  const updateAccess = (
    id: string,
    patch: { visibility?: 'gm' | 'players'; players_can_edit?: boolean },
  ) => {
    const entry = model.entryById.get(id);
    if (!entry || !isGm || busy) return;
    submit.mutate({
      intent: {
        kind: 'update_journal_entry',
        id,
        title: null,
        markdown: null,
        visibility: null,
        players_can_edit: null,
        ...patch,
      },
      expectedVersion: entry.version,
    });
  };

  return {
    submit,
    importImages,
    importAudio,
    importing,
    busy,
    pending,
    renaming,
    setRenaming,
    confirm,
    setConfirm,
    moving,
    setMoving,
    moveFolder,
    setMoveFolder,
    setPlayError,
    startCreate,
    startLibraryFolder,
    startPlaylist,
    finishCreate,
    canRename,
    finishRename,
    confirmationFor,
    remove,
    moveItem,
    moveAsset,
    canDrop,
    addToPlaylist,
    openItem,
    updateAccess,
    error: submit.error ?? importImages.error ?? importAudio.error ?? playError,
  };
}
export type LibraryCommands = ReturnType<typeof useLibraryCommands>;
