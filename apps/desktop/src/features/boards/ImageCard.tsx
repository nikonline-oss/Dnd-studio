import { useTranslation } from 'react-i18next';
import { useSnapshotSelect } from '@/shared/game/useGame';
import { assetUrl } from '@/shared/ipc/client';

export function ImageCard({ assetId }: { assetId: string }) {
  const { t } = useTranslation();
  const asset = useSnapshotSelect((s) => s.assets.find((a) => a.id === assetId));
  if (!asset) return <p className="muted">{t('boards.unavailable')}</p>;
  return (
    <img
      className="board-image"
      src={assetUrl(asset.display_sha256 ?? asset.thumbnail_sha256)}
      alt={asset.original_name ?? ''}
      draggable={false}
    />
  );
}
