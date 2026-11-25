import { useTranslation } from 'react-i18next';
import { useSnapshotSelect } from '@/shared/game/useGame';
import { assetUrl, type BoardLink } from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';
import { Icon } from '@/shared/ui/Icon';
import { openBoardLink } from './boardNavigation';

/** A card that opens a map, a journal entry or a sheet; players may not see the target. */
export function LinkCard({ target }: { target: BoardLink }) {
  const { t } = useTranslation();
  const name = useSnapshotSelect((s) => {
    switch (target.kind) {
      case 'map':
        return s.maps.find((m) => m.id === target.id)?.name;
      case 'journal':
        return s.journal.find((e) => e.id === target.id)?.title;
      case 'character':
        return s.characters.find((c) => c.id === target.id)?.name;
    }
  });
  // A map link shows the map's picture.
  const picture = useSnapshotSelect((s) => {
    if (target.kind !== 'map') return null;
    const map = s.maps.find((m) => m.id === target.id);
    const asset = s.assets.find((a) => a.id === map?.background_asset_id);
    return asset ? assetUrl(asset.thumbnail_sha256) : null;
  });
  const openMap = useSelection((s) => s.openMap);
  const openJournal = useSelection((s) => s.openJournal);
  const openCharacter = useSelection((s) => s.openCharacter);
  const icon = { map: 'map', journal: 'book', character: 'user' } as const;
  const open = () => {
    openBoardLink(target, { openMap, openJournal, openCharacter });
  };
  return (
    <button
      type="button"
      className="board-link"
      disabled={name === undefined}
      onPointerDown={(e) => {
        e.stopPropagation();
      }}
      onClick={open}
    >
      {picture && <img className="board-link-picture" src={picture} alt="" draggable={false} />}
      <span className="board-link-caption">
        <Icon name={icon[target.kind]} />
        <span>{name ?? t('boards.unavailable')}</span>
      </span>
    </button>
  );
}
