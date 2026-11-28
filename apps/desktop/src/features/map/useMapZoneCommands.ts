import { useEffect, useState } from 'react';
import type { TFunction } from 'i18next';
import type { MapDto, ZoneDto, ZoneShape } from '@/shared/ipc/client';
import type { useSubmitIntent } from '@/shared/game/useGame';
import { uuidv7 } from '@/shared/ipc/uuid';
import type { MapScene, ZoneEditCallbacks } from './MapScene';
import { useZoneTool, zoneParts } from './zoneTool';
import { useSceneCallbackRef } from './useSceneCallbackRef';
import { zoneUpdateRequest } from './zoneUpdateRequest';

interface Context {
  map: MapDto | undefined;
  zones: ZoneDto[] | undefined;
  scene: MapScene | null;
  submit: ReturnType<typeof useSubmitIntent>;
  t: TFunction;
}

/** Rename state and the existing versioned scene commands, at their original effect position. */
export function useMapZoneCommands({ map, zones, scene, submit, t }: Context) {
  // Another map: nothing of the last one stays selected or renamed.
  const shownMapIdForZones = map?.id;
  const [renaming, setRenaming] = useState<string | null>(null);
  const [renamingOn, setRenamingOn] = useState(shownMapIdForZones);
  if (renamingOn !== shownMapIdForZones) {
    setRenamingOn(shownMapIdForZones);
    setRenaming(null);
  }
  useEffect(() => {
    useZoneTool.getState().select(null);
  }, [shownMapIdForZones]);
  const zoneEdits = useSceneCallbackRef<Omit<ZoneEditCallbacks, 'onRename'>>(
    {
      onSelect: () => undefined,
      onEdit: () => undefined,
    },
    {
      onSelect: (zoneId) => {
        useZoneTool.getState().select(zoneId);
      },
      onEdit: (zone, edit) => {
        submit.mutate(
          zoneUpdateRequest(zone, {
            name: null,
            shape: edit.shape ?? null,
            label: edit.label ?? null,
          }),
          { onError: () => scene?.clearZoneOverride() },
        );
      },
    },
  );
  const renamed = renaming ? zones?.find((z) => z.id === renaming) : undefined;
  const renameAt = renamed && scene ? scene.zoneLabelOnCanvas(renamed.id) : null;
  const rename = (name: string) => {
    setRenaming(null);
    const trimmed = name.trim();
    if (!renamed || trimmed === '' || trimmed === renamed.name) return;
    submit.mutate(zoneUpdateRequest(renamed, { name: trimmed, shape: null }));
  };
  const sendZone = useSceneCallbackRef<(shape: ZoneShape) => void>(
    () => undefined,
    (shape) => {
      if (!map) return;
      const drawing = useZoneTool.getState().drawing;
      const target =
        drawing.mode === 'new' ? undefined : zones?.find((z) => z.id === drawing.zoneId);
      if (drawing.mode !== 'new' && target) {
        submit.mutate(
          zoneUpdateRequest(target, {
            name: null,
            shape:
              drawing.mode === 'replace'
                ? shape
                : { type: 'union', parts: [...zoneParts(target.shape), shape] },
          }),
        );
        // One rectangle per request; then back to the tool chosen before.
        useZoneTool.getState().draw({ mode: 'new' });
        return;
      }
      submit.mutate({
        intent: {
          kind: 'create_zone',
          id: uuidv7(),
          map_id: map.id,
          name: `${t('zones.newName')} ${(zones?.length ?? 0) + 1}`,
          shape,
        },
      });
    },
  );

  return { zoneEdits, sendZone, setRenaming, renamed, renameAt, rename };
}
