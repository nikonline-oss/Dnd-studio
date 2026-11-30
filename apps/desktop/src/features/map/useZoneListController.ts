import { useRef } from 'react';
import { useZoneTool } from './zoneTool';
import { zoneUpdateRequest } from './zoneUpdateRequest';
import { useListCommands } from '@/shared/ui/useListCommands';
import { useCampaign, useSnapshotSelect, useSubmitIntent } from '@/shared/game/useGame';
import type { ZoneDto } from '@/shared/ipc/client';

/** List-local refs and shared commands; captured zone/version policies remain with callers. */
export function useZoneListController(mapId: string) {
  const submit = useSubmitIntent();
  const commands = useListCommands();
  const { data: campaign } = useCampaign();
  const isGm = campaign?.role === 'gm' || campaign?.role === 'co_gm';
  const colorInputs = useRef(new Map<string, HTMLInputElement>());
  const zones = useSnapshotSelect((s) => s.zones.filter((z) => z.map_id === mapId)) ?? [];
  const drawing = useZoneTool((s) => s.drawing);
  const draw = useZoneTool((s) => s.draw);
  const ticked = useZoneTool((s) => s.ticked).filter((id) => zones.some((z) => z.id === id));
  const toggle = useZoneTool((s) => s.toggle);
  const clearTicks = useZoneTool((s) => s.clearTicks);
  const editing = useZoneTool((s) => s.editing);
  const selected = useZoneTool((s) => s.selected);
  const [into, ...from] = ticked;
  const target = zones.find((z) => z.id === into);

  const actions = {
    create: () => {
      useZoneTool.getState().create();
    },
    edit: (id: string) => {
      const tool = useZoneTool.getState();
      tool.setEditing(true);
      tool.select(id);
    },
    rename: (zone: ZoneDto, name: string) => {
      submit.mutate(zoneUpdateRequest(zone, { name, shape: null }));
    },
    redraw: (id: string) => {
      draw({ mode: 'replace', zoneId: id });
    },
    addPart: (id: string) => {
      draw({ mode: 'add', zoneId: id });
    },
    remove: (zone: ZoneDto) => {
      submit.mutate({
        intent: { kind: 'delete_zone', id: zone.id },
        expectedVersion: zone.version,
      });
    },
    merge: (target: ZoneDto, from: string[]) => {
      submit.mutate(
        { intent: { kind: 'merge_zones', into: target.id, from }, expectedVersion: target.version },
        { onSuccess: clearTicks },
      );
    },
  };

  return {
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
  };
}

export type ZoneListController = ReturnType<typeof useZoneListController>;
