import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { assetUrl, type AssetDto, type MapDto } from '@/shared/ipc/client';
import type { TriggerUpdate } from './triggerEditorTypes';

export function TriggerMapsFields({
  mapIds,
  maps,
  assets,
  initialManyMaps,
  update,
}: {
  mapIds: string[];
  maps: MapDto[];
  assets: AssetDto[];
  initialManyMaps: boolean;
  update: TriggerUpdate;
}) {
  const { t } = useTranslation();
  // Discard updates the data but keeps this local mode; the version-keyed Form resets both.
  const [manyMaps, setManyMaps] = useState(initialManyMaps);
  const boundMaps = maps.filter((map) => mapIds.includes(map.id));
  return (
    <fieldset className="trigger-section">
      <legend>{t('triggers.mapsTitle', { defaultValue: 'Maps' })}</legend>
      <p className="muted trigger-hint">
        {t('triggers.mapsHint', {
          defaultValue:
            'Map cards and connections are created on each board containing this trigger when you save.',
        })}
      </p>
      {maps.length > 1 && (
        <div
          className="trigger-maps-mode"
          role="radiogroup"
          aria-label={t('triggers.mapsTitle', { defaultValue: 'Maps' })}
        >
          <label className="inline">
            <input
              type="radio"
              checked={!manyMaps}
              onChange={() => {
                setManyMaps(false);
                update({ map_ids: mapIds.slice(0, 1) });
              }}
            />
            {t('triggers.oneMap', { defaultValue: 'One map' })}
          </label>
          <label className="inline">
            <input
              type="radio"
              checked={manyMaps}
              onChange={() => {
                setManyMaps(true);
              }}
            />
            {t('triggers.manyMaps', { defaultValue: 'Several maps' })}
          </label>
        </div>
      )}
      {manyMaps ? (
        <>
          {maps.map((map) => (
            <label className="inline" key={map.id}>
              <input
                type="checkbox"
                checked={mapIds.includes(map.id)}
                onChange={(e) => {
                  update({
                    map_ids: e.target.checked
                      ? [...mapIds, map.id]
                      : mapIds.filter((id) => id !== map.id),
                  });
                }}
              />
              {map.name}
            </label>
          ))}
          {mapIds
            .filter((id) => !maps.some((m) => m.id === id))
            .map((id) => (
              <label key={id} className="inline">
                <input
                  type="checkbox"
                  checked
                  onChange={() => {
                    update({ map_ids: mapIds.filter((m) => m !== id) });
                  }}
                />
                {t('picker.gone')}
              </label>
            ))}
        </>
      ) : (
        <label className="trigger-field">
          <span>{t('triggers.map', { defaultValue: 'Map' })}</span>
          <select
            value={mapIds[0] ?? ''}
            onChange={(e) => {
              update({ map_ids: e.target.value ? [e.target.value] : [] });
            }}
          >
            <option value="">{t('triggers.chooseMap', { defaultValue: 'Choose a map…' })}</option>
            {maps.map((map) => (
              <option key={map.id} value={map.id}>
                {map.name}
              </option>
            ))}
            {mapIds
              .filter((id) => !maps.some((m) => m.id === id))
              .map((id) => (
                <option key={id} value={id}>
                  {t('picker.gone')}
                </option>
              ))}
          </select>
        </label>
      )}
      {boundMaps.length > 0 && (
        <div className="trigger-map-previews">
          {boundMaps.map((map) => {
            const asset = assets.find((a) => a.id === map.background_asset_id);
            return asset?.thumbnail_sha256 ? (
              <img
                key={map.id}
                className="trigger-map-preview"
                src={assetUrl(asset.thumbnail_sha256)}
                alt={map.name}
                title={map.name}
              />
            ) : (
              <span key={map.id} className="trigger-map-preview placeholder" title={map.name}>
                {map.name}
              </span>
            );
          })}
        </div>
      )}
      <p className="muted trigger-hint">
        {t('triggers.rearmHint', {
          defaultValue: 'Saving any edit rearms this trigger on every selected map.',
        })}
      </p>
    </fieldset>
  );
}
