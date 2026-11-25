import { useTranslation } from 'react-i18next';
import { labelText } from '@/shared/i18n/label';
import type { MapDto, SystemRulesDto, TriggerEvent, ZoneDto } from '@/shared/ipc/client';
import { EVENT_TYPES, newEvent } from './triggerEvents';
import { triggerZoneChoices } from './triggerZones';
import type { TriggerUpdate } from './triggerEditorTypes';

export function TriggerEventFields({
  event,
  rules,
  maps,
  zones,
  mapIds,
  update,
}: {
  event: TriggerEvent;
  rules: SystemRulesDto | null;
  maps: MapDto[];
  zones: ZoneDto[];
  mapIds: string[];
  update: TriggerUpdate;
}) {
  const { t, i18n } = useTranslation();
  const lang = i18n.resolvedLanguage ?? i18n.language;
  return (
    <fieldset className="trigger-section">
      <legend>{t('triggers.whenTitle')}</legend>
      <label className="trigger-field">
        <span>{t('triggers.event')}</span>
        <select
          value={event.type}
          onChange={(e) => {
            update({ event: newEvent(e.target.value as TriggerEvent['type']) });
          }}
        >
          {EVENT_TYPES.map((type) => (
            <option key={type} value={type}>
              {t(`triggers.events.${type}`)}
            </option>
          ))}
        </select>
      </label>
      {(event.type === 'roll_in_zone' || event.type === 'token_entered_zone') && (
        <div className="trigger-field">
          <label>
            <span>{t('triggers.zoneName', { defaultValue: 'Zone name' })}</span>
            <select
              value={event.zone}
              aria-invalid={!zones.some((z) => z.id === event.zone)}
              onChange={(e) => {
                update({ event: { ...event, zone: e.target.value } });
              }}
            >
              <option value="">
                {t('triggers.chooseZone', { defaultValue: 'Choose a zone name…' })}
              </option>
              {triggerZoneChoices(zones, mapIds, event.zone).map((zone) => (
                <option key={zone.id} value={zone.id}>
                  {zone.name} — {maps.find((m) => m.id === zone.map_id)?.name ?? t('picker.gone')}
                </option>
              ))}
            </select>
          </label>
          <p className="muted trigger-hint">
            {t('triggers.zoneNameHint', {
              defaultValue:
                'Matches this exact zone name on each selected map (case-sensitive, ignoring surrounding spaces).',
            })}
          </p>
        </div>
      )}
      {event.type === 'roll_in_zone' && (
        <div className="trigger-field">
          <span>{t('triggers.rolls')}</span>
          <div className="trigger-rolls">
            {(rules?.rolls ?? []).map((roll) => (
              <label key={roll.id} className="inline">
                <input
                  type="checkbox"
                  checked={event.rolls.includes(roll.id)}
                  onChange={(e) => {
                    const rolls = e.target.checked
                      ? [...event.rolls, roll.id]
                      : event.rolls.filter((r) => r !== roll.id);
                    update({ event: { ...event, rolls } });
                  }}
                />
                {labelText(roll.label, lang)}
              </label>
            ))}
            {event.rolls.length === 0 && <span className="muted">{t('triggers.anyRoll')}</span>}
          </div>
        </div>
      )}
      {event.type === 'item_received' && (
        <label className="trigger-field">
          <span>{t('items.name')}</span>
          <input
            value={event.name}
            maxLength={200}
            onChange={(e) => {
              update({ event: { type: 'item_received', name: e.target.value } });
            }}
          />
        </label>
      )}
    </fieldset>
  );
}
