import { useState } from 'react';
import type { Intent, Library } from '@/shared/ipc/client';
import type { useSubmitIntent } from '@/shared/game/useGame';
import { mediaRenameRequest } from '@/shared/game/mediaRenameRequest';
import { uuidv7 } from '@/shared/ipc/uuid';
import type { MediaEdit, Target } from './mediaFolderTypes';

interface Context {
  library: Library;
  folderId: string | null;
  isGm: boolean;
  submit: ReturnType<typeof useSubmitIntent>;
}

export function useMediaFolderCommands({ library, folderId, isGm, submit }: Context) {
  const [edit, setEdit] = useState<MediaEdit | null>(null);
  const [name, setName] = useState('');
  const [destination, setDestination] = useState('');

  const begin = (kind: MediaEdit['kind'], target: Target, parent: string | null = folderId) => {
    submit.reset();
    setName(
      !target
        ? ''
        : 'file' in target
          ? (target.file.original_name ?? '')
          : 'playlist' in target
            ? target.playlist.name
            : target.folder.name,
    );
    setDestination(
      !target
        ? (parent ?? '')
        : 'file' in target
          ? (target.file.folder_id ?? '')
          : 'playlist' in target
            ? (target.playlist.folder_id ?? '')
            : (target.folder.parent ?? ''),
    );
    setEdit({ kind, target, parent });
  };
  const save = () => {
    if (!edit || !isGm || submit.isPending) return;
    const current = edit.target;
    let intent: Intent;
    let version: number | undefined;
    if (edit.kind === 'create')
      intent = {
        kind: 'create_library_folder',
        id: uuidv7(),
        library,
        parent: edit.parent,
        name: name.trim(),
      };
    else if (edit.kind === 'createPlaylist')
      intent = {
        kind: 'create_playlist',
        id: uuidv7(),
        name: name.trim(),
        folder_id: edit.parent,
        asset_ids: [],
      };
    else if (!current) return;
    else if ('playlist' in current) {
      version = current.playlist.version;
      if (edit.kind === 'delete') intent = { kind: 'delete_playlist', id: current.playlist.id };
      else if (edit.kind === 'rename')
        ({ intent, expectedVersion: version } = mediaRenameRequest(current, name.trim()));
      // The only remaining edit a playlist supports.
      else
        intent = {
          kind: 'move_playlist',
          id: current.playlist.id,
          folder_id: destination || null,
        };
    } else {
      version = 'file' in current ? current.file.version : current.folder.version;
      if (edit.kind === 'delete' && 'folder' in current)
        intent = { kind: 'delete_library_folder', id: current.folder.id };
      else if (edit.kind === 'rename')
        ({ intent, expectedVersion: version } = mediaRenameRequest(current, name.trim()));
      else if (edit.kind === 'move')
        intent =
          'file' in current
            ? { kind: 'move_asset', id: current.file.id, folder_id: destination || null }
            : { kind: 'move_library_folder', id: current.folder.id, parent: destination || null };
      else return;
    }
    submit.mutate(
      { intent, ...(version === undefined ? {} : { expectedVersion: version }) },
      {
        onSuccess: () => {
          setEdit(null);
        },
      },
    );
  };
  return { edit, setEdit, name, setName, destination, setDestination, begin, save };
}

export type MediaFolderCommands = ReturnType<typeof useMediaFolderCommands>;
