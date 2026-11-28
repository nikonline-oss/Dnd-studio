import type { TFunction } from 'i18next';
import { assetUrl, type AssetDto, type Library, type PlaylistDto } from '@/shared/ipc/client';
import { SessionAudioPlayer } from '@/shared/ui/SessionAudioPlayer';
import { PlaylistView } from './PlaylistView';
import type { MediaContext } from './mediaFolderTypes';

interface Props {
  library: Library;
  selectedPlaylist: PlaylistDto | undefined;
  asset: AssetDto | undefined;
  context: MediaContext;
  t: TFunction;
}

export function MediaFolderPreview({ library, selectedPlaylist, asset, context, t }: Props) {
  return (
    <div
      className="media-folder-preview"
      onContextMenu={(event) => {
        context(
          event,
          selectedPlaylist ? { playlist: selectedPlaylist } : asset ? { file: asset } : null,
        );
      }}
    >
      {selectedPlaylist ? (
        <PlaylistView key={selectedPlaylist.id} playlist={selectedPlaylist} />
      ) : !asset ? (
        <p className="muted">{t('media.selectFile')}</p>
      ) : library === 'audio' ? (
        <SessionAudioPlayer key={asset.id} assetId={asset.id} />
      ) : (
        <>
          <h2>{asset.original_name}</h2>
          {asset.usage === 'map' && !asset.display_sha256 && asset.tiles.length > 0 ? (
            <div
              role="img"
              aria-label={asset.original_name ?? ''}
              className="media-tiled-image"
              style={{ aspectRatio: `${asset.width} / ${asset.height}` }}
            >
              {asset.tiles.map((tile) => (
                <img
                  key={`${tile.x}:${tile.y}`}
                  alt=""
                  src={assetUrl(tile.sha256)}
                  style={{
                    left: `${(tile.x / asset.width) * 100}%`,
                    top: `${(tile.y / asset.height) * 100}%`,
                    width: `${(tile.width / asset.width) * 100}%`,
                    height: `${(tile.height / asset.height) * 100}%`,
                  }}
                />
              ))}
            </div>
          ) : (
            <img
              className="media-full-image"
              src={assetUrl(asset.display_sha256 ?? asset.thumbnail_sha256)}
              alt={asset.original_name ?? ''}
            />
          )}
        </>
      )}
    </div>
  );
}
