import { useCallback, useEffect, useRef, useState, type DragEvent } from 'react';
import type { PlaylistDto } from '@/shared/ipc/client';
import type { FolderTarget } from './tree';
import type { Item } from './libraryItems';
import type { LibraryTree } from './useLibraryTree';
import type { LibraryCommands } from './useLibraryCommands';
import { canAppendTrack } from './mediaHelpers';

const DRAG_TYPE = 'application/x-dndstudio-library';

export function useLibraryDragDrop(tree: LibraryTree, commands: LibraryCommands) {
  const { model } = tree;
  const { canDrop, moveItem, addToPlaylist } = commands;
  const dragged = useRef<Item | null>(null);
  const [dropKey, setDropKey] = useState<string | null>(null);
  const finishDrag = useCallback(() => {
    dragged.current = null;
    setDropKey(null);
  }, []);
  useEffect(() => {
    const end = () => {
      finishDrag();
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') finishDrag();
    };
    window.addEventListener('dragend', end);
    window.addEventListener('drop', end);
    window.addEventListener('blur', end);
    window.addEventListener('keydown', onKey);
    return () => {
      window.removeEventListener('dragend', end);
      window.removeEventListener('drop', end);
      window.removeEventListener('blur', end);
      window.removeEventListener('keydown', onKey);
      finishDrag();
    };
  }, [finishDrag]);

  const startDrag = (event: DragEvent, item: Item) => {
    finishDrag();
    dragged.current = item;
    event.dataTransfer.setData(DRAG_TYPE, `${item.kind}:${item.id}`);
    event.dataTransfer.effectAllowed = 'move';
  };
  const onRowDragOver = (event: DragEvent, target: FolderTarget | null, key: string) => {
    const item = dragged.current;
    if (!item) return;
    event.stopPropagation();
    if (!canDrop(item, target)) {
      setDropKey(null);
      return;
    }
    event.preventDefault();
    event.dataTransfer.dropEffect = 'move';
    setDropKey(key);
  };
  const onRowDrop = (event: DragEvent, target: FolderTarget | null) => {
    const item = dragged.current;
    if (!item) return;
    event.preventDefault();
    event.stopPropagation();
    finishDrag();
    if (!canDrop(item, target)) return;
    moveItem(item, target);
  };
  const onDragLeave = (event: DragEvent, key: string) => {
    const next = event.relatedTarget;
    if (next instanceof Node && event.currentTarget.contains(next)) return;
    setDropKey((current) => (current === key ? null : current));
  };

  const canAddToPlaylist = (playlist: PlaylistDto): boolean => {
    const item = dragged.current;
    if (item?.kind !== 'asset') return false;
    const asset = model.assetById.get(item.id);
    return canAppendTrack(playlist, asset);
  };
  const onPlaylistDragOver = (event: DragEvent, playlist: PlaylistDto) => {
    if (!dragged.current) return;
    event.stopPropagation();
    if (!canAddToPlaylist(playlist)) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = 'copy';
    setDropKey(`p:${playlist.id}`);
  };
  const onPlaylistDrop = (event: DragEvent, playlist: PlaylistDto) => {
    if (!dragged.current) return;
    event.preventDefault();
    event.stopPropagation();
    const allowed = canAddToPlaylist(playlist);
    const item = dragged.current;
    finishDrag();
    if (!allowed || item.kind !== 'asset') return;
    addToPlaylist(playlist, item.id);
  };
  return {
    dropKey,
    startDrag,
    finishDrag,
    onRowDragOver,
    onRowDrop,
    onDragLeave,
    onPlaylistDragOver,
    onPlaylistDrop,
  };
}
export type LibraryDragDrop = ReturnType<typeof useLibraryDragDrop>;
