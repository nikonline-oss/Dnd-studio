import type { AssetDto } from '@/shared/ipc/client';
import type { useSubmitIntent } from '@/shared/game/useGame';
import { assetLibrary, type FolderTarget } from './tree';
import type { Item } from './libraryItems';
import type { LibraryTree } from './useLibraryTree';

/** Moving preserves each namespace's rules; UI drag/drop and dialogs share these commands. */
export function createLibraryMoves(
  tree: LibraryTree,
  submit: ReturnType<typeof useSubmitIntent>,
  busy: boolean,
) {
  const { model, isGm, selected, setSelected, expandJournalPath, expandLibraryPath } = tree;
  /** Moves the dragged item into `target` (`null`: the root of its own namespace). */
  const moveItem = (item: Item, target: FolderTarget | null) => {
    if (!isGm || busy) return;
    switch (item.kind) {
      case 'entry': {
        const entry = model.entryById.get(item.id);
        const folder = target?.kind === 'journal' ? target.id : null;
        if (!entry || entry.folder_id === folder) return;
        submit.mutate({
          intent: {
            kind: 'move_journal_entry',
            id: entry.id,
            folder_id: folder,
            sort_order: model.entries(folder).length,
          },
          expectedVersion: entry.version,
        });
        expandJournalPath(folder);
        return;
      }
      case 'journalFolder': {
        const folder = model.journalFolders.get(item.id);
        const parent = target?.kind === 'journal' ? target.id : null;
        if (!folder || folder.parent === parent || model.isInsideJournal(parent, folder.id)) return;
        submit.mutate({
          intent: {
            kind: 'move_journal_folder',
            id: folder.id,
            parent,
            sort_order: model.journalSubfolders(parent).length,
          },
          expectedVersion: folder.version,
        });
        expandJournalPath(parent);
        return;
      }
      case 'libraryFolder': {
        const folder = model.libraryFolders.get(item.id);
        const parent = target?.kind === 'library' ? target.id : null;
        if (!folder || folder.parent === parent || model.isInsideLibrary(parent, folder.id)) return;
        if (parent !== null && model.libraryOf(parent) !== folder.library) return;
        submit.mutate({
          intent: { kind: 'move_library_folder', id: folder.id, parent },
          expectedVersion: folder.version,
        });
        expandLibraryPath(parent);
        return;
      }
      case 'asset': {
        const asset = model.assetById.get(item.id);
        const parent = target?.kind === 'library' ? target.id : null;
        if (!asset || (asset.folder_id ?? null) === parent) return;
        if (parent !== null && model.libraryOf(parent) !== assetLibrary(asset)) return;
        moveAsset(asset, parent);
        return;
      }
      case 'playlist':
        return;
    }
  };

  const moveAsset = (asset: AssetDto, folderId: string | null) => {
    submit.mutate({
      intent: { kind: 'move_asset', id: asset.id, folder_id: folderId },
      expectedVersion: asset.version,
    });
    if (selected?.kind === 'asset' && selected.id === asset.id) setSelected(null);
  };

  const canDrop = (item: Item, target: FolderTarget | null): boolean => {
    switch (item.kind) {
      case 'entry':
        return target === null || target.kind === 'journal';
      case 'journalFolder':
        return (
          target === null ||
          (target.kind === 'journal' && !model.isInsideJournal(target.id, item.id))
        );
      case 'libraryFolder': {
        if (target === null) return true;
        const folder = model.libraryFolders.get(item.id);
        return (
          target.kind === 'library' &&
          folder !== undefined &&
          model.libraryOf(target.id) === folder.library &&
          !model.isInsideLibrary(target.id, folder.id)
        );
      }
      case 'asset': {
        if (target === null) return true;
        const asset = model.assetById.get(item.id);
        return (
          target.kind === 'library' &&
          asset !== undefined &&
          model.libraryOf(target.id) === assetLibrary(asset)
        );
      }
      case 'playlist':
        return false;
    }
  };

  return { moveItem, moveAsset, canDrop };
}
