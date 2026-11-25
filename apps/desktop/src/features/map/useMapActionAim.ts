import { useEffect } from 'react';
import { useActionAim } from '@/shared/state/actionAim';
import { useSettings } from '@/shared/settings/settings';
import type { CampaignInfo, MapDto, PluginAction, Snapshot } from '@/shared/ipc/client';
import type { useSubmitIntent } from '@/shared/game/useGame';
import type { MapScene } from './MapScene';
import { tokenPosition } from './tokenMath';
import { mapActionAvailability, mapActionChoices } from './mapActionLookup';
import { mapActionPoint } from './mapActionPoint';

interface Context {
  snapshot: Snapshot | undefined;
  campaign: CampaignInfo | null | undefined;
  map: MapDto | undefined;
  scene: MapScene | null;
  selectedTokenId: string | null;
  isGm: boolean;
  submit: ReturnType<typeof useSubmitIntent>;
}

/** One shared aim store and the host's existing mutation; effects retain their order. */
export function useMapActionAim({
  snapshot,
  campaign,
  map,
  scene,
  selectedTokenId,
  isGm,
  submit,
}: Context) {
  const effects = useSettings((s) => s.pluginEffects);
  const opacity = useSettings((s) => s.pluginEffectOpacity);
  const sharedAim = useActionAim((s) => s.aim);
  const setAim = useActionAim((s) => s.setAim);
  const aim = sharedAim?.mapId === map?.id ? sharedAim : null;
  const { selectedToken, ownsSelected, choices } = mapActionChoices(
    snapshot,
    campaign,
    map?.id,
    selectedTokenId,
    isGm,
  );
  const aimedAvailability = mapActionAvailability(
    snapshot?.rules_view,
    aim?.source,
    aim?.action.id,
  );
  useEffect(() => {
    scene?.showPluginArea(0, 0, 0, '#ffffff');
  }, [scene, map?.id, aim?.action.id]);
  useEffect(() => {
    if (!scene || !map) return;
    const draw = () => {
      scene.showPluginEffects(
        effects ? (snapshot?.plugin_runtime?.visuals ?? []).filter((v) => v.map === map.id) : [],
        map.grid.cell_size,
        opacity,
      );
    };
    draw();
    const recent = (snapshot?.plugin_runtime?.visuals ?? []).filter(
      (v) => v.map === map.id && Date.now() - v.at_ms < v.visual.duration_ms,
    );
    if (!effects || recent.length === 0) return;
    const timer = window.setInterval(() => {
      draw();
      if (recent.every((v) => Date.now() - v.at_ms >= v.visual.duration_ms))
        window.clearInterval(timer);
    }, 50);
    return () => {
      window.clearInterval(timer);
    };
  }, [scene, map, snapshot?.plugin_runtime?.visuals, effects, opacity]);
  useEffect(() => {
    const source = snapshot?.tokens.find((t) => t.id === aim?.source);
    const range =
      mapActionAvailability(snapshot?.rules_view, source?.id, aim?.action.id)?.range_cells ?? 0;
    scene?.showPluginRange(
      source ? source.x / 16 : 0,
      source ? source.y / 16 : 0,
      aim && map ? range * map.grid.cell_size : 0,
      aim?.action.distance_metric === 'chebyshev',
    );
    return () => {
      scene?.showPluginRange(0, 0, 0, false);
    };
  }, [scene, aim, map, snapshot?.rules_view, snapshot?.tokens]);
  useEffect(() => {
    if (!aim?.point || !map) {
      scene?.showPluginArea(0, 0, 0, '#ffffff');
      return;
    }
    scene?.showPluginArea(
      aim.point.x / 16,
      aim.point.y / 16,
      (aim.action.radius_cells ?? 0.4) * map.grid.cell_size,
      aim.action.visual.color,
    );
  }, [scene, aim, map]);
  const aimAt = (clientX: number, clientY: number, canvas: HTMLCanvasElement) => {
    if (!scene || !map || !aim) return null;
    const rect = canvas.getBoundingClientRect();
    const at = scene.canvasToMap(clientX - rect.left, clientY - rect.top);
    const point = tokenPosition(at, map);
    scene.showPluginArea(
      point.x / 16,
      point.y / 16,
      (aim.action.radius_cells ?? 0.4) * map.grid.cell_size,
      aim.action.visual.color,
    );
    return mapActionPoint(snapshot, map, aim, at, point);
  };
  const choose = (action: PluginAction) => {
    if (!selectedToken) return;
    setAim({
      source: selectedToken.id,
      mapId: selectedToken.map_id,
      action,
      point: action.target_self
        ? { x: selectedToken.x, y: selectedToken.y, target: selectedToken.id }
        : null,
    });
  };
  const retarget = () => {
    if (aim) setAim({ ...aim, point: null });
  };
  const confirm = () => {
    if (!aim?.point) return;
    submit.mutate(
      {
        intent: {
          kind: 'execute_plugin_action',
          source: aim.source,
          action: aim.action.id,
          target: aim.point.target,
          x: aim.point.x,
          y: aim.point.y,
        },
      },
      {
        onSuccess: () => {
          setAim(null);
          scene?.showPluginArea(0, 0, 0, '#ffffff');
        },
      },
    );
  };
  const cancel = () => {
    setAim(null);
    scene?.showPluginArea(0, 0, 0, '#ffffff');
  };
  return {
    aim,
    setAim,
    aimAt,
    selectedToken,
    ownsSelected,
    choices,
    range: aimedAvailability?.range_cells ?? 0,
    enabled: Boolean(aimedAvailability?.enabled),
    choose,
    retarget,
    confirm,
    cancel,
  };
}
