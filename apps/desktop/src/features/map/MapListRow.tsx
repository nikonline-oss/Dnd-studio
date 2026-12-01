import type { TFunction } from 'i18next';
import type { AssetDto, MapDto } from '@/shared/ipc/client';
import type { MenuItem } from '@/shared/ui/Menu';
import { Icon } from '@/shared/ui/Icon';
import { ConfirmDelete } from '@/shared/ui/IconButton';
import { InlineEdit } from '@/shared/ui/InlineEdit';
import { mapListRowMenuItems } from './mapListMenuItems';
import type { MapListController } from './useMapListController';

type Props = Pick<MapListController, 'commands' | 'selectedId' | 'openMap' | 'isGm' | 'actions'> & {
  map: MapDto;
  background: AssetDto | undefined;
  backgroundItems: MenuItem[];
  t: TFunction;
};

export function MapListRow({
  map,
  background,
  commands,
  selectedId,
  openMap,
  isGm,
  actions,
  backgroundItems,
  t,
}: Props) {
  return (
    <li
      onContextMenu={(e) => {
        commands.context(
          e,
          mapListRowMenuItems({ map, isGm, openMap, commands, actions, backgroundItems, t }),
        );
      }}
      className="nav-row"
      aria-current={map.id === selectedId}
      onClick={() => {
        openMap(map.id);
      }}
    >
      <Icon name={background ? 'image' : 'grid'} className="row-icon" />
      {isGm ? (
        <InlineEdit
          value={map.name}
          label={t('maps.rename')}
          onCommit={(name) => {
            actions.rename(map, name);
          }}
        />
      ) : (
        <span className="row-name">{map.name}</span>
      )}
      {isGm && (
        <label
          className="eye-toggle"
          data-on={map.visible_to_players}
          title={map.visible_to_players ? t('maps.visible') : t('maps.hidden')}
          onClick={(e) => {
            e.stopPropagation();
          }}
        >
          <input
            type="checkbox"
            className="visually-hidden"
            aria-label={t('maps.visibleHint')}
            checked={map.visible_to_players}
            onChange={(e) => {
              actions.setVisibility(map, e.target.checked);
            }}
          />
          <Icon name={map.visible_to_players ? 'eye' : 'eyeOff'} />
        </label>
      )}
      {isGm && (
        <span className="row-actions">
          <ConfirmDelete
            label={t('maps.delete')}
            onConfirm={() => {
              actions.remove(map);
            }}
          />
        </span>
      )}
    </li>
  );
}
