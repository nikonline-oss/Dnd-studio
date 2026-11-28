import type { TFunction } from 'i18next';
import {
  assetUrl,
  type AssetDto,
  type Library,
  type LibraryFolderDto,
  type PlaylistDto,
} from '@/shared/ipc/client';
import { Icon } from '@/shared/ui/Icon';
import type { MediaContext, OpenMedia } from './mediaFolderTypes';

interface Props {
  library: Library;
  folderId: string | null;
  folder: LibraryFolderDto | undefined;
  childFolders: LibraryFolderDto[];
  playlists: PlaylistDto[];
  files: AssetDto[];
  selectedPlaylist: PlaylistDto | undefined;
  asset: AssetDto | undefined;
  context: MediaContext;
  openMedia: OpenMedia;
  t: TFunction;
}

export function MediaFolderFiles({
  library,
  folderId,
  folder,
  childFolders,
  playlists,
  files,
  selectedPlaylist,
  asset,
  context,
  openMedia,
  t,
}: Props) {
  return (
    <aside
      className="media-folder-files"
      onContextMenu={(event) => {
        context(event, null);
      }}
    >
      <header>
        <strong>{folder?.name ?? t(`${library}.title`)}</strong>
        {folderId && (
          <button
            onClick={() => {
              openMedia(library, folder?.parent ?? null);
            }}
          >
            {t('media.up')}
          </button>
        )}
      </header>
      <div role="listbox" aria-label={t('media.files')}>
        {childFolders.map((child) => (
          <button
            key={child.id}
            onContextMenu={(event) => {
              context(event, { folder: child });
            }}
            role="option"
            aria-selected={false}
            onClick={() => {
              openMedia(library, child.id);
            }}
          >
            ▸ {child.name}
          </button>
        ))}
        {playlists.map((playlist) => (
          <button
            key={playlist.id}
            onContextMenu={(event) => {
              context(event, { playlist });
            }}
            role="option"
            aria-selected={selectedPlaylist?.id === playlist.id}
            onClick={() => {
              openMedia(library, folderId, `playlist:${playlist.id}`);
            }}
          >
            <Icon name="playlist" />
            <span>{playlist.name}</span>
          </button>
        ))}
        {files.map((file) => (
          <button
            key={file.id}
            onContextMenu={(event) => {
              context(event, { file });
            }}
            role="option"
            aria-selected={asset?.id === file.id}
            onClick={() => {
              openMedia(library, folderId, file.id);
            }}
          >
            {library === 'images' && <img src={assetUrl(file.thumbnail_sha256)} alt="" />}
            <span>{file.original_name ?? file.sha256.slice(0, 12)}</span>
          </button>
        ))}
      </div>
      {files.length === 0 && childFolders.length === 0 && playlists.length === 0 && (
        <p className="muted">{t('media.empty')}</p>
      )}
    </aside>
  );
}
