import { useTranslation } from 'react-i18next';
import type { MapDto, ZoneDto } from '@/shared/ipc/client';
import { RuleSelect, ChangeModeField, DiceField } from './RuleFields';
import { AttackFields } from './AttackFields';
import type { RuleActionFieldsProps } from './stepActions';

export function ResourceActionFields({
  action,
  onChange: set,
  rules,
  targetZones,
  maps,
}: RuleActionFieldsProps<'change_resource'> & { targetZones: ZoneDto[]; maps: MapDto[] }) {
  const { t } = useTranslation();
  return (
    <>
      <RuleSelect
        label={t('triggers.resource')}
        value={action.resource}
        options={rules?.resources ?? []}
        onChange={(resource) => {
          set({ ...action, resource });
        }}
      />
      <ChangeModeField
        heal={action.heal}
        onChange={(heal) => {
          set({ ...action, heal });
        }}
      />
      <label className="trigger-field">
        <span>{t('triggers.target')}</span>
        <select
          value={action.target?.type ?? 'activator'}
          onChange={(e) => {
            const type = e.target.value;
            set({
              ...action,
              target:
                type === 'zone'
                  ? { type: 'zone', id: targetZones[0]?.id ?? '' }
                  : { type: type as 'activator' | 'map' },
            });
          }}
        >
          <option value="activator">{t('triggers.targets.activator')}</option>
          <option value="zone">{t('triggers.targets.zone')}</option>
          <option value="map">{t('triggers.targets.map')}</option>
        </select>
      </label>
      {(action.target?.type ?? 'activator') === 'zone' && (
        <label className="trigger-field">
          <span>{t('triggers.targetZone')}</span>
          <select
            value={action.target?.type === 'zone' ? action.target.id : ''}
            aria-invalid={
              !targetZones.some(
                (z) => z.id === (action.target?.type === 'zone' ? action.target.id : ''),
              )
            }
            onChange={(e) => {
              set({ ...action, target: { type: 'zone', id: e.target.value } });
            }}
          >
            <option value="">{t('triggers.chooseZone')}</option>
            {targetZones.map((zone) => (
              <option key={zone.id} value={zone.id}>
                {zone.name} — {maps.find((m) => m.id === zone.map_id)?.name ?? t('picker.gone')}
              </option>
            ))}
          </select>
        </label>
      )}
      <p className="muted trigger-hint">{t('triggers.targetHint')}</p>
      <DiceField
        value={action.dice}
        onChange={(dice) => {
          set({ ...action, dice });
        }}
      />
      <span className="trigger-field">
        <span />
        <label className="inline">
          <input
            type="checkbox"
            checked={action.attack != null}
            onChange={(e) => {
              set({
                ...action,
                attack: e.target.checked ? { dice: '1d20', hit: '@total >= @ac' } : null,
              });
            }}
          />
          {t('triggers.attack')}
        </label>
      </span>
      {action.attack != null && (
        <AttackFields
          action={action}
          onChange={(next) => {
            set(next);
          }}
        />
      )}
      <span className="trigger-field">
        <span />
        <label className="inline">
          <input
            type="checkbox"
            checked={action.manual ?? false}
            onChange={(e) => {
              set({ ...action, manual: e.target.checked });
            }}
          />
          {t('triggers.manualRoll')}
        </label>
      </span>
      {(action.manual ?? false) && <p className="muted trigger-hint">{t('triggers.manualHint')}</p>}
    </>
  );
}
