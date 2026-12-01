import { useTranslation } from 'react-i18next';
import { useMapListController } from './useMapListController';
import { mapListBackgroundItems } from './mapListMenuItems';
import { MapListToolbar } from './MapListToolbar';
import { MapListRow } from './MapListRow';
import { ErrorText } from '@/shared/ui/ErrorText';
import { NavSection } from '@/shared/ui/NavSection';
import { NAV_ROW_HEIGHT, VirtualList } from '@/shared/ui/VirtualList';

/** Navigator: maps of the campaign. Every change is an intent; the list updates from events. */
export function MapList() {
  const { t } = useTranslation();
  const {
    assets,
    submit,
    commands,
    selectedId,
    openMap,
    maps,
    isGm,
    remote,
    importMap,
    addMap,
    actions,
  } = useMapListController(t);
  const backgroundItems = mapListBackgroundItems({ isGm, remote, addMap, importMap, t });
  return (
    <div
      onContextMenu={(e) => {
        commands.context(e, backgroundItems);
      }}
    >
      <NavSection
        icon="map"
        title={t('maps.title')}
        count={maps.length}
        actions={
          <MapListToolbar
            isGm={isGm}
            remote={remote}
            importMap={importMap}
            submit={submit}
            addMap={addMap}
            t={t}
          />
        }
      >
        {maps.length === 0 && <p className="nav-empty">{t('maps.empty')}</p>}
        <VirtualList
          items={maps}
          rowHeight={NAV_ROW_HEIGHT}
          getKey={(map) => map.id}
          label={t('maps.title')}
          renderRow={(map) => {
            const background = assets?.find((a) => a.id === map.background_asset_id);
            return (
              <MapListRow
                key={map.id}
                map={map}
                background={background}
                commands={commands}
                selectedId={selectedId}
                openMap={openMap}
                isGm={isGm}
                actions={actions}
                backgroundItems={backgroundItems}
                t={t}
              />
            );
          }}
        />
        <ErrorText error={importMap.error ?? submit.error} />
      </NavSection>
      {commands.ui}
    </div>
  );
}
