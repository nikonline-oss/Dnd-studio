import { useCallback, useId, useMemo, useRef, useState } from 'react';
import type { Library } from '@/shared/ipc/client';
import { useCampaign, useSnapshotSelect } from '@/shared/game/useGame';
import { useRemote } from '@/shared/game/useRemote';
import { useSelection } from '@/shared/state/selection';
import { assetLibrary, LibraryTreeModel, playerView, type LibraryRow } from './tree';
import { journalKey, libraryKey, type Item } from './libraryItems';

const EXPANDED_KEY = 'dndstudio.library.expanded';
function loadExpanded(key: string | null): ReadonlySet<string> | null {
  if (!key) return null;
  try {
    const raw: unknown = JSON.parse(localStorage.getItem(key) ?? 'null');
    if (!Array.isArray(raw)) return null;
    return new Set(raw.filter((value): value is string => typeof value === 'string'));
  } catch {
    return null;
  }
}

function saveExpanded(key: string | null, set: ReadonlySet<string>) {
  if (!key) return;
  try {
    localStorage.setItem(key, JSON.stringify([...set]));
  } catch {
    // Storage blocked or full: the tree still works, it just won't remember.
  }
}

/** Snapshot model, selection and remembered expansion of the campaign tree. */
export function useLibraryTree() {
  const { data: campaign } = useCampaign();
  const journal = useSnapshotSelect((s) => s.journal);
  const journalFolders = useSnapshotSelect((s) => s.journal_folders);
  const libraryFolders = useSnapshotSelect((s) => s.library_folders);
  const assets = useSnapshotSelect((s) => s.assets);
  const playlists = useSnapshotSelect((s) => s.playlists);
  const sounds = useSnapshotSelect((s) => s.sounds);
  const isGm = campaign?.role === 'gm' || campaign?.role === 'co_gm';
  const remote = useRemote();
  const canImport =
    isGm &&
    (remote === null ||
      remote.status.state === 'online' ||
      (remote.hosted && remote.status.state === 'reconnecting'));
  const treeRef = useRef<HTMLUListElement>(null);
  const treeId = useId();

  const model = useMemo(() => {
    const view = isGm
      ? { entries: journal ?? [], folders: journalFolders ?? [] }
      : playerView(journal ?? [], journalFolders ?? []);
    return new LibraryTreeModel({
      entries: view.entries,
      journalFolders: view.folders,
      libraryFolders: isGm ? (libraryFolders ?? []) : [],
      assets: isGm ? (assets ?? []) : [],
      playlists: isGm ? (playlists ?? []) : [],
    });
  }, [journal, journalFolders, libraryFolders, assets, playlists, isGm]);

  const storageKey = campaign?.path ? `${EXPANDED_KEY}:${campaign.path}` : null;
  const [expandedState, setExpandedState] = useState<ReadonlySet<string> | null>(() =>
    loadExpanded(storageKey),
  );
  const [expandedFor, setExpandedFor] = useState(storageKey);
  if (expandedFor !== storageKey) {
    // Another campaign: its own remembered expansion (or the default).
    setExpandedFor(storageKey);
    setExpandedState(loadExpanded(storageKey));
  }
  const defaultExpanded = useMemo(
    () => new Set((libraryFolders ?? []).map((folder) => libraryKey(folder.id))),
    [libraryFolders],
  );
  const expanded = expandedState ?? defaultExpanded;
  const updateExpanded = useCallback(
    (change: (next: Set<string>) => void) => {
      setExpandedState((previous) => {
        const next = new Set(previous ?? defaultExpanded);
        change(next);
        saveExpanded(storageKey, next);
        return next;
      });
    },
    [defaultExpanded, storageKey],
  );
  const expand = useCallback(
    (keys: string[]) => {
      updateExpanded((next) => {
        for (const key of keys) next.add(key);
      });
    },
    [updateExpanded],
  );

  const [selected, setSelected] = useState<Item | null>(null);
  const [query, setQuery] = useState('');
  const openId = useSelection((state) => state.journalId);
  const openJournal = useSelection((state) => state.openJournal);
  const openMedia = useSelection((state) => state.openMedia);
  const active = useSelection((state) => state.active);
  const lastBoard = useSelection((state) => state.tabs.findLast((tab) => tab.kind === 'board'));
  const boardId = active?.kind === 'board' ? active.id : (lastBoard?.id ?? null);
  const current: Item | null = selected ?? (openId ? { kind: 'entry', id: openId } : null);

  // An entry opened anywhere (a tab, a link) is revealed once: its folders open, but a user can
  // still collapse them afterwards.
  const openFolder = openId ? (model.entryById.get(openId)?.folder_id ?? null) : null;
  const [revealed, setRevealed] = useState<string | null>(null);
  if (revealed !== openFolder) {
    setRevealed(openFolder);
    if (openFolder) {
      const keys = model.journalPath(openFolder).map((id) => journalKey(id));
      setExpandedState((previous) => {
        const next = new Set(previous ?? defaultExpanded);
        for (const key of keys) next.add(key);
        return next;
      });
    }
  }

  const toggle = (key: string) => {
    updateExpanded((next) => {
      if (!next.delete(key)) next.add(key);
    });
  };
  const expandAll = () => {
    updateExpanded((next) => {
      for (const folder of model.journalFolders.keys()) next.add(journalKey(folder));
      for (const folder of model.libraryFolders.keys()) next.add(libraryKey(folder));
    });
  };
  const collapseAll = () => {
    updateExpanded((next) => {
      next.clear();
    });
  };

  const journalTarget = ((): string | null => {
    if (selected?.kind === 'journalFolder') return selected.id;
    if (selected?.kind === 'entry') return model.entryById.get(selected.id)?.folder_id ?? null;
    // No row selected: an entry open in a tab still decides where a new sibling goes.
    if (active?.kind === 'journal') return model.entryById.get(active.id)?.folder_id ?? null;
    return null;
  })();
  const libraryTarget = ((): { parent: string | null; library: Library } => {
    if (selected?.kind === 'libraryFolder') {
      const folder = model.libraryFolders.get(selected.id);
      return {
        parent: folder?.id ?? null,
        library: folder?.library ?? 'images',
      };
    }
    if (selected?.kind === 'asset') {
      const asset = model.assetById.get(selected.id);
      return {
        parent: asset?.folder_id ?? null,
        library: asset ? assetLibrary(asset) : 'images',
      };
    }
    if (selected?.kind === 'playlist') {
      return { parent: null, library: 'audio' };
    }
    // No row selected: the open media tab says whether folders are for pictures or for sound.
    if (active?.kind === 'audio' || active?.kind === 'images') {
      return { parent: null, library: active.kind };
    }
    return { parent: null, library: 'images' };
  })();

  const expandJournalPath = (folder: string | null) => {
    expand(model.journalPath(folder).map((id) => journalKey(id)));
  };
  const expandLibraryPath = (folder: string | null) => {
    expand(model.libraryPath(folder).map((id) => libraryKey(id)));
  };

  const toggleRow = (row: LibraryRow) => {
    if (row.kind === 'journalFolder') toggle(journalKey(row.folder.id));
    else if (row.kind === 'libraryFolder') toggle(libraryKey(row.folder.id));
  };

  return {
    campaign,
    isGm,
    canImport,
    model,
    sounds,
    treeRef,
    treeId,
    expanded,
    selected,
    setSelected,
    query,
    setQuery,
    openId,
    openJournal,
    openMedia,
    boardId,
    current,
    toggle,
    toggleRow,
    expandAll,
    collapseAll,
    journalTarget,
    libraryTarget,
    expandJournalPath,
    expandLibraryPath,
  };
}
export type LibraryTree = ReturnType<typeof useLibraryTree>;
