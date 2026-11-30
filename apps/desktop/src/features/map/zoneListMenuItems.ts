import type { TFunction } from 'i18next';
import type { ZoneListController } from './useZoneListController';
import type { ZoneDto } from '@/shared/ipc/client';
import type { MenuItem } from '@/shared/ui/Menu';

type BackgroundProps = Pick<ZoneListController, 'isGm' | 'target' | 'from' | 'actions'> & {
  t: TFunction;
};

/** Menu actions keep the values captured when useListCommands opens the menu. */
export function zoneBackgroundItems({ isGm, target, from, actions, t }: BackgroundProps) {
  const backgroundItems = isGm
    ? [
        {
          label: t('zones.new', { defaultValue: 'Draw new zone' }),
          onSelect: () => {
            actions.create();
          },
        },
        {
          label: t('zones.merge', { name: target?.name ?? '' }),
          disabled: !target || from.length === 0,
          onSelect: () => {
            if (target) actions.merge(target, from);
          },
        },
      ]
    : [];

  return backgroundItems;
}

type RowProps = Pick<ZoneListController, 'commands' | 'colorInputs' | 'toggle' | 'actions'> & {
  zone: ZoneDto;
  backgroundItems: MenuItem[];
  t: TFunction;
};

export function zoneRowMenuItems({
  zone,
  commands,
  colorInputs,
  toggle,
  actions,
  backgroundItems,
  t,
}: RowProps): MenuItem[] {
  return [
    {
      label: t('zones.editOne', { name: zone.name }),
      onSelect: () => {
        actions.edit(zone.id);
      },
    },
    {
      label: t('zones.rename'),
      onSelect: () => {
        commands.rename(t('zones.rename'), zone.name, (name) => {
          actions.rename(zone, name);
        });
      },
    },
    {
      label: t('zones.color', { name: zone.name }),
      onSelect: () => colorInputs.current.get(zone.id)?.click(),
    },
    {
      label: t('zones.redraw'),
      onSelect: () => {
        actions.redraw(zone.id);
      },
    },
    {
      label: t('zones.addPart'),
      onSelect: () => {
        actions.addPart(zone.id);
      },
    },
    {
      label: t('zones.tick', { name: zone.name }),
      onSelect: () => {
        toggle(zone.id);
      },
    },
    {
      label: t('zones.delete'),
      onSelect: () => {
        commands.confirm(t('zones.delete') + ': ' + zone.name, () => {
          actions.remove(zone);
        });
      },
    },
    ...backgroundItems,
  ];
}
