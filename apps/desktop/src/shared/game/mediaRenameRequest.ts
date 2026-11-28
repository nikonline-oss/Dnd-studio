import type { AssetDto, LibraryFolderDto, PlaylistDto } from '@/shared/ipc/client';
import type { IntentRequest } from './useGame';

export type MediaTarget =
  { file: AssetDto } | { folder: LibraryFolderDto } | { playlist: PlaylistDto };

/** Only the request; callers retain trimming, no-op and target snapshot policies. */
export function mediaRenameRequest(target: MediaTarget, name: string): IntentRequest {
  if ('playlist' in target)
    return {
      intent: {
        kind: 'update_playlist',
        id: target.playlist.id,
        name,
        tracks: target.playlist.tracks,
      },
      expectedVersion: target.playlist.version,
    };
  if ('file' in target)
    return {
      intent: { kind: 'rename_asset', id: target.file.id, name },
      expectedVersion: target.file.version,
    };
  return {
    intent: { kind: 'rename_library_folder', id: target.folder.id, name },
    expectedVersion: target.folder.version,
  };
}
