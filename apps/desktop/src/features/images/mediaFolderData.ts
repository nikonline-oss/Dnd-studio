import type { AssetDto, Library, LibraryFolderDto, PlaylistDto } from '@/shared/ipc/client';

export function mediaFiles(assets: readonly AssetDto[], library: Library, folderId: string | null) {
  return assets
    .filter(
      (a) =>
        (library === 'audio' ? a.usage === 'audio' : a.usage !== 'audio') &&
        (a.folder_id ?? null) === folderId,
    )
    .sort((a, b) => (a.original_name ?? '').localeCompare(b.original_name ?? ''));
}

export function mediaPlaylists(
  playlists: readonly PlaylistDto[],
  library: Library,
  folderId: string | null,
) {
  return playlists
    .filter((p) => library === 'audio' && (p.folder_id ?? null) === folderId)
    .sort((a, b) => a.name.localeCompare(b.name));
}

export function mediaDescendants(folders: readonly LibraryFolderDto[], id: string) {
  const ids = new Set([id]);
  let changed = true;
  while (changed) {
    changed = false;
    for (const candidate of folders) {
      if (candidate.parent && ids.has(candidate.parent) && !ids.has(candidate.id)) {
        ids.add(candidate.id);
        changed = true;
      }
    }
  }
  return ids;
}

export function mediaFolderPath(folders: readonly LibraryFolderDto[], id: string) {
  const parts: string[] = [];
  const seen = new Set<string>();
  let cursor: string | null = id;
  while (cursor && !seen.has(cursor)) {
    seen.add(cursor);
    const f = folders.find((item) => item.id === cursor);
    if (!f) break;
    parts.unshift(f.name);
    cursor = f.parent;
  }
  return parts.join(' / ');
}
