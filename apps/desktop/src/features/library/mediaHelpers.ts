import type { AssetDto, PlaylistDto } from '@/shared/ipc/client';

const MAX_TRACKS = 100; // Protocol MAX_PLAYLIST_TRACKS.

/** Both the drop target and the command use the same track eligibility check. */
export function canAppendTrack(playlist: PlaylistDto, asset: AssetDto | undefined): boolean {
  return (
    asset !== undefined &&
    asset.usage === 'audio' &&
    playlist.tracks.length < MAX_TRACKS &&
    !playlist.tracks.some((track) => track.asset_id === asset.id)
  );
}

/** How a picture is written into a journal text (ADR-0024). */
export function pictureMarkdown(asset: AssetDto): string {
  const alt = (asset.original_name ?? '').replace(/\.[a-z0-9]+$/i, '').replace(/[[\]]/g, '');
  return `![${alt}](asset:${asset.id})`;
}
