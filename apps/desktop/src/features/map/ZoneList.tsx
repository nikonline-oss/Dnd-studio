import { useTranslation } from 'react-i18next';
import { useZoneListController } from './useZoneListController';
import { zoneBackgroundItems } from './zoneListMenuItems';
import { ZoneRow } from './ZoneRow';
import { ZoneDrawingNotice } from './ZoneDrawingNotice';
import { ZoneMergeControls } from './ZoneMergeControls';
import { ErrorText } from '@/shared/ui/ErrorText';
import { Icon } from '@/shared/ui/Icon';

/**
 * The zones of a map (ADR-0024), GM roles only: rename, edit on the map, redraw, add a part, merge
 * ticked zones, delete. New zones are drawn with the map's zone tool.
 */
export function ZoneList({ mapId }: { mapId: string }) {
  const { t } = useTranslation();
  const controller = useZoneListController(mapId);
  const {
    submit,
    commands,
    isGm,
    colorInputs,
    zones,
    drawing,
    draw,
    ticked,
    toggle,
    editing,
    selected,
    from,
    target,
    actions,
  } = controller;
  const backgroundItems = zoneBackgroundItems({ isGm, target, from, actions, t });
  if (!isGm) return null;
  return (
    <div
      onContextMenu={(e) => {
        commands.context(e, backgroundItems);
      }}
    >
      <section className="inspector-section">
        <h3 className="section-title">
          <Icon name="zone" />
          {t('zones.title')}
        </h3>
        {zones.length === 0 && <p className="muted">{t('zones.empty')}</p>}
        {drawing.mode !== 'new' && <ZoneDrawingNotice drawing={drawing} draw={draw} t={t} />}
        <ul className="zone-list" aria-label={t('zones.title')}>
          {zones.map((zone) => (
            <ZoneRow
              key={zone.id}
              zone={zone}
              commands={commands}
              colorInputs={colorInputs}
              editing={editing}
              selected={selected}
              ticked={ticked}
              toggle={toggle}
              submit={submit}
              actions={actions}
              backgroundItems={backgroundItems}
              t={t}
            />
          ))}
        </ul>
        {ticked.length > 0 && (
          <ZoneMergeControls target={target} from={from} submit={submit} actions={actions} t={t} />
        )}
        <ErrorText error={submit.error} />
      </section>
      {commands.ui}
    </div>
  );
}
