import type { TFunction } from 'i18next';
import { zoneRowMenuItems } from './zoneListMenuItems';
import type { ZoneListController } from './useZoneListController';
import type { ZoneDto } from '@/shared/ipc/client';
import type { MenuItem } from '@/shared/ui/Menu';
import { ConfirmDelete, IconButton } from '@/shared/ui/IconButton';
import { InlineEdit } from '@/shared/ui/InlineEdit';

type Props = Pick<
  ZoneListController,
  'commands' | 'colorInputs' | 'editing' | 'selected' | 'ticked' | 'toggle' | 'submit' | 'actions'
> & { zone: ZoneDto; backgroundItems: MenuItem[]; t: TFunction };

export function ZoneRow({
  zone,
  commands,
  colorInputs,
  editing,
  selected,
  ticked,
  toggle,
  submit,
  actions,
  backgroundItems,
  t,
}: Props) {
  return (
    <li
      onContextMenu={(e) => {
        commands.context(
          e,
          zoneRowMenuItems({ zone, commands, colorInputs, toggle, actions, backgroundItems, t }),
        );
      }}
      className="nav-row"
      aria-current={editing && zone.id === selected ? 'true' : undefined}
    >
      <input
        type="checkbox"
        aria-label={t('zones.tick', { name: zone.name })}
        checked={ticked.includes(zone.id)}
        onChange={() => {
          toggle(zone.id);
        }}
      />
      <input
        ref={(element) => {
          if (element) colorInputs.current.set(zone.id, element);
          else colorInputs.current.delete(zone.id);
        }}
        type="color"
        aria-label={t('zones.color', { name: zone.name })}
        title={t('zones.color', { name: zone.name })}
        value={`#${(zone.color ?? 0x9b7bff).toString(16).padStart(6, '0')}`}
        disabled={submit.isPending}
        onChange={(event) => {
          submit.mutate({
            intent: {
              kind: 'set_zone_color',
              id: zone.id,
              color: Number.parseInt(event.target.value.slice(1), 16),
            },
            expectedVersion: zone.version,
          });
        }}
      />
      <InlineEdit
        value={zone.name}
        label={t('zones.rename')}
        onCommit={(name) => {
          actions.rename(zone, name);
        }}
      />
      {(['sight', 'effect'] as const).map((channel) => (
        <label key={channel} className="zone-occlusion-option">
          <input
            type="checkbox"
            aria-label={t(`zones.block${channel === 'sight' ? 'Sight' : 'Effect'}`, {
              name: zone.name,
            })}
            checked={zone.occlusion?.[channel] ?? false}
            disabled={submit.isPending}
            onChange={(event) => {
              submit.mutate({
                intent: {
                  kind: 'set_zone_occlusion',
                  id: zone.id,
                  occlusion: {
                    sight: zone.occlusion?.sight ?? false,
                    effect: zone.occlusion?.effect ?? false,
                    [channel]: event.target.checked,
                  },
                },
                expectedVersion: zone.version,
              });
            }}
          />
          {t(`zones.${channel === 'sight' ? 'sight' : 'effect'}`)}
        </label>
      ))}
      <span className="row-actions">
        <IconButton
          icon="pointer"
          label={t('zones.editOne', { name: zone.name })}
          onClick={() => {
            actions.edit(zone.id);
          }}
        />
        <IconButton
          icon="brush"
          label={t('zones.redraw')}
          onClick={() => {
            actions.redraw(zone.id);
          }}
        />
        <IconButton
          icon="plus"
          label={t('zones.addPart')}
          onClick={() => {
            actions.addPart(zone.id);
          }}
        />
        <ConfirmDelete
          label={t('zones.delete')}
          onConfirm={() => {
            actions.remove(zone);
          }}
        />
      </span>
    </li>
  );
}
