import { useMutation } from '@tanstack/react-query';
import type { TFunction } from 'i18next';
import { mapUpdateRequest } from '@/shared/game/mapUpdateRequest';
import { useListCommands } from '@/shared/ui/useListCommands';
import { useCampaign, useSnapshotSelect, useSubmitIntent } from '@/shared/game/useGame';
import { useRemote } from '@/shared/game/useRemote';
import { ipc, type MapDto } from '@/shared/ipc/client';
import { uuidv7 } from '@/shared/ipc/uuid';
import { useSelection } from '@/shared/state/selection';
import { useToast } from '@/shared/ui/Toast';

const DEFAULT_GRID = { kind: 'square', cell_size: 70, offset_x: 0, offset_y: 0 } as const;

/** Existing list hooks and map commands; callers keep their guards and snapshot capture. */
export function useMapListController(t: TFunction) {
  const assets = useSnapshotSelect((s) => s.assets);
  const submit = useSubmitIntent();
  const commands = useListCommands();
  const selectedId = useSelection((s) => s.mapId);
  const openMap = useSelection((s) => s.openMap);
  const maps = useSnapshotSelect((s) => s.maps) ?? [];
  const { data: campaign } = useCampaign();
  const isGm = campaign?.role === 'gm' || campaign?.role === 'co_gm';
  const remote = useRemote();
  const showToast = useToast((s) => s.show);

  // The file is picked in a native dialog on the Rust side; the map arrives as game events.
  const importMap = useMutation({
    mutationFn: ipc.assetImportMap,
    onSuccess: (imported) => {
      if (!imported) return;
      openMap(imported.map_id);
      if (imported.downscaled) {
        showToast(
          t('maps.downscaled', {
            width: imported.source_width,
            height: imported.source_height,
          }),
        );
      }
    },
  });

  const addMap = () => {
    const id = uuidv7();
    submit.mutate(
      {
        intent: {
          kind: 'create_map',
          id,
          name: `${t('maps.newName')} ${maps.length + 1}`,
          background_asset_id: null,
          // Logical size without a background image (ADR-0016); fixed after creation.
          width: 4000,
          height: 3000,
          grid: DEFAULT_GRID,
          visible_to_players: false,
        },
      },
      {
        onSuccess: () => {
          openMap(id);
        },
      },
    );
  };

  const actions = {
    rename: (map: MapDto, name: string) => {
      submit.mutate(mapUpdateRequest(map, { name }));
    },
    setVisibility: (map: MapDto, visible: boolean) => {
      submit.mutate(mapUpdateRequest(map, { visible_to_players: visible }));
    },
    remove: (map: MapDto) => {
      submit.mutate({ intent: { kind: 'delete_map', id: map.id }, expectedVersion: map.version });
    },
  };
  return {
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
  };
}

export type MapListController = ReturnType<typeof useMapListController>;
