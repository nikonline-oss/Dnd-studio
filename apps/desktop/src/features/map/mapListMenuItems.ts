import type { TFunction } from 'i18next';
import type { MapDto } from '@/shared/ipc/client';
import type { MenuItem } from '@/shared/ui/Menu';
import type { MapListController } from './useMapListController';

type BackgroundProps = Pick<MapListController, 'isGm' | 'remote' | 'addMap' | 'importMap'> & {
  t: TFunction;
};
export function mapListBackgroundItems({ isGm, remote, addMap, importMap, t }: BackgroundProps) {
  const backgroundItems = isGm
    ? [
        { label: t('maps.add'), onSelect: addMap },
        ...(remote === null
          ? [
              {
                label: t('maps.import'),
                onSelect: () => {
                  importMap.mutate();
                },
              },
            ]
          : []),
      ]
    : [];
  return backgroundItems;
}

type RowProps = Pick<MapListController, 'isGm' | 'openMap' | 'commands' | 'actions'> & {
  map: MapDto;
  backgroundItems: MenuItem[];
  t: TFunction;
};

export function mapListRowMenuItems({
  map,
  isGm,
  openMap,
  commands,
  actions,
  backgroundItems,
  t,
}: RowProps): MenuItem[] {
  return [
    {
      label: t('context.open'),
      onSelect: () => {
        openMap(map.id);
      },
    },
    ...(isGm
      ? [
          {
            label: t('maps.rename'),
            onSelect: () => {
              commands.rename(t('maps.rename'), map.name, (name) => {
                actions.rename(map, name);
              });
            },
          },
          {
            label: t(map.visible_to_players ? 'context.hidePlayers' : 'context.showPlayers'),
            onSelect: () => {
              actions.setVisibility(map, !map.visible_to_players);
            },
          },
          {
            label: t('maps.delete'),
            onSelect: () => {
              commands.confirm(`${t('maps.delete')}: ${map.name}`, () => {
                actions.remove(map);
              });
            },
          },
        ]
      : []),
    ...backgroundItems,
  ];
}
