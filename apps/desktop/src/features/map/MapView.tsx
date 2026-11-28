import { useActionAim } from '@/shared/state/actionAim';
import type { Application } from 'pixi.js';
import { useEffect, useState, type DragEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { FogToolbar, sceneTool } from './FogToolbar';
import type { MapScene, TokenMove } from './MapScene';
import { mountMapScene, mapRendererError, type MapSceneFailure } from './mapSceneHost';
import { useSceneCallbackRef } from './useSceneCallbackRef';
import { snapToGrid, tokenPosition } from './tokenMath';
import { tokenViews } from './tokenViews';
import { useMapActionAim } from './useMapActionAim';
import { MapActionButtons } from './MapActionButtons';
import { MapActionConfirm } from './MapActionConfirm';
import { useMapToolState } from './useMapToolState';
import { useMapZoneCommands } from './useMapZoneCommands';
import { MapZoneRename } from './MapZoneRename';
import { CHARACTER_DRAG_TYPE } from '@/shared/dragTypes';
import {
  useCampaign,
  useSnapshot,
  useSnapshotSelect,
  useSubmitIntent,
} from '@/shared/game/useGame';
import { useShownMap } from '@/shared/game/useShownMap';
import { useSelection } from '@/shared/state/selection';
import type { FogOpKind, FogShape } from '@/shared/ipc/client';
import { uuidv7 } from '@/shared/ipc/uuid';
import { PixiHost } from '@/shared/pixi/PixiHost';
import { ErrorText } from '@/shared/ui/ErrorText';
import { Icon } from '@/shared/ui/Icon';
import { IconButton } from '@/shared/ui/IconButton';

/**
 * Center tab: the selected map on a Pixi canvas (ADR-0017). Wheel zooms at the cursor, drag pans.
 * GM roles draw fog (ADR-0019) and see it translucent; players see it opaque.
 * Players without a selection see the first map shared with them.
 */
export function MapView({ mapId }: { mapId?: string } = {}) {
  const { t } = useTranslation();
  const { data: snapshot } = useSnapshot();
  const { data: campaign } = useCampaign();
  const submit = useSubmitIntent();
  const isGm = campaign?.role === 'gm' || campaign?.role === 'co_gm';
  const map = useShownMap(mapId);
  const selectedTokenId = useSelection((s) => s.tokenId);
  const combat = useSnapshotSelect((s) => s.combats.some((entry) => entry.map_id === map?.id));
  const triggerZones = useSnapshotSelect((s) =>
    s.triggers.flatMap(({ definition }) =>
      definition.event.type === 'roll_in_zone' || definition.event.type === 'token_entered_zone'
        ? [definition.event.zone]
        : [],
    ),
  );
  const background = map && snapshot?.assets.find((a) => a.id === map.background_asset_id);
  const fog = map && snapshot?.fog.find((f) => f.map_id === map.id);
  const [scene, setScene] = useState<MapScene | null>(null);
  useEffect(() => {
    const cancel = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        scene?.cancelMovement();
        useActionAim.getState().setAim(null);
      }
    };
    window.addEventListener('keydown', cancel);
    return () => {
      window.removeEventListener('keydown', cancel);
    };
  }, [scene]);
  const actionAim = useMapActionAim({
    snapshot,
    campaign,
    map,
    scene,
    selectedTokenId,
    isGm,
    submit,
  });
  const { aim, setAim, aimAt } = actionAim;
  const [failure, setFailure] = useState<MapSceneFailure | null>(null);
  const { tool, chooseTool, selectedZone } = useMapToolState();

  useEffect(() => {
    scene?.show(map ?? null, background ?? null, fog ?? null, isGm);
  }, [scene, map, background, fog, isGm]);

  useEffect(() => {
    scene?.setTool(isGm ? sceneTool(tool) : null);
    scene?.setZoneEditing(isGm && tool.shape === 'zone_edit');
  }, [scene, tool, isGm]);

  // Zones are the GM's (ADR-0024); players never receive any.
  const zones = useSnapshotSelect((s) => s.zones.filter((z) => z.map_id === map?.id));
  useEffect(() => {
    scene?.setZones(isGm ? (zones ?? []) : [], selectedZone, isGm && combat ? triggerZones : []);
  }, [scene, zones, isGm, selectedZone, combat, triggerZones]);
  useEffect(() => {
    scene?.setCombatMovement(Boolean(combat) && !aim);
  }, [scene, combat, aim]);
  const { zoneEdits, sendZone, setRenaming, renamed, renameAt, rename } = useMapZoneCommands({
    map,
    zones,
    scene,
    submit,
    t,
  });

  const shownMapId = map?.id;
  useEffect(() => {
    if (!scene) return;
    scene.setTokens(
      shownMapId && snapshot && campaign
        ? tokenViews(snapshot, shownMapId, campaign, selectedTokenId)
        : [],
    );
  }, [scene, shownMapId, snapshot, campaign, selectedTokenId]);

  // Token moves are last-write-wins: no version, a new intent id each (ADR-0003).
  const sendMove = useSceneCallbackRef<(move: TokenMove) => void>(
    () => undefined,
    ({ id, x, y }) => {
      submit.mutate({ intent: { kind: 'move_token', id, x, y } });
    },
  );

  // Token clicks follow the freshest snapshot (the scene outlives renders): a token with a
  // character shows its sheet in the inspector; other tokens are edited through the inspector.
  const tokenClick = useSceneCallbackRef<(tokenId: string | null) => void>(
    () => undefined,
    (tokenId) => {
      const selection = useSelection.getState();
      if (tokenId === null) {
        selection.selectToken(null);
        return;
      }
      const token = snapshot?.tokens.find((entry) => entry.id === tokenId);
      if (token?.character_id) {
        selection.selectToken(null);
        selection.selectCharacter(token.character_id);
      } else {
        selection.selectToken(tokenId);
      }
    },
  );

  // The scene is created once; its fog callback reads the current map through this ref.
  const sendFog = useSceneCallbackRef<(kind: FogOpKind, shapes: FogShape[]) => void>(
    () => undefined,
    (kind, shapes) => {
      if (!map) return;
      // One intent per shape, in order: a long stroke is several operations (ADR-0019).
      void shapes
        .reduce(
          (previous, shape) =>
            previous.then(() =>
              submit.mutateAsync({
                intent: { kind: 'apply_fog', map_id: map.id, op: { id: uuidv7(), kind, shape } },
              }),
            ),
          Promise.resolve<unknown>(undefined),
        )
        .catch(() => undefined); // shown by ErrorText below
    },
  );

  const onReady = (app: Application) =>
    mountMapScene(app, {
      sendFog,
      sendMove,
      tokenClick,
      sendZone,
      zoneEdits,
      setScene,
      setFailure,
      setRenaming,
    });
  const onError = (error: unknown) => {
    mapRendererError(error, setFailure);
  };

  // A character dragged from the navigator becomes a token where it is dropped (GM roles).
  const canDrop = isGm && map !== undefined && scene !== null;
  const [dropping, setDropping] = useState(false);
  const accepts = (e: DragEvent<HTMLDivElement>) =>
    canDrop && e.dataTransfer.types.includes(CHARACTER_DRAG_TYPE);

  const dropCharacter = (e: DragEvent<HTMLDivElement>) => {
    const characterId = e.dataTransfer.getData(CHARACTER_DRAG_TYPE);
    const character = snapshot?.characters.find((c) => c.id === characterId);
    if (!map || !scene || !character) return;
    const box = e.currentTarget.getBoundingClientRect();
    const at = scene.canvasToMap(e.clientX - box.left, e.clientY - box.top);
    const onMap = (v: number, max: number) => Number.isFinite(v) && v >= 0 && v <= max;
    if (!onMap(at.x, map.width) || !onMap(at.y, map.height)) return;
    // Snapped to the grid unless Alt is held, like a moved token.
    const { x, y } = tokenPosition(e.altKey ? at : snapToGrid(at, map.grid), map);
    submit.mutate({
      intent: {
        kind: 'create_token',
        id: uuidv7(),
        map_id: map.id,
        character_id: character.id,
        asset_id: null,
        name: character.name,
        x,
        y,
        rotation: 0,
        scale: 1,
        layer: 'tokens',
        visible: true,
        disposition: 'neutral',
      },
    });
  };

  return (
    <div
      className="map-view"
      data-dropping={dropping}
      onPointerMoveCapture={(e) => {
        if (aim && !aim.point && e.target instanceof HTMLCanvasElement)
          aimAt(e.clientX, e.clientY, e.target);
      }}
      onPointerDownCapture={(e) => {
        if (!aim || e.button !== 0 || !(e.target instanceof HTMLCanvasElement)) return;
        e.stopPropagation();
        e.preventDefault();
        const point = aimAt(e.clientX, e.clientY, e.target);
        if (point) setAim({ ...aim, point });
      }}
      onDragOver={(e) => {
        if (!accepts(e)) return;
        e.preventDefault();
        e.dataTransfer.dropEffect = 'copy';
        setDropping(true);
      }}
      onDragLeave={(e) => {
        // Leaving for a child (toolbar, canvas) is not leaving the map.
        if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setDropping(false);
      }}
      onDrop={(e) => {
        setDropping(false);
        if (!accepts(e)) return;
        e.preventDefault();
        dropCharacter(e);
      }}
    >
      <PixiHost onReady={onReady} onError={onError} />
      {combat && (
        <button
          className="map-cancel-movement"
          onClick={() => {
            scene?.cancelMovement();
          }}
        >
          {t('maps.cancelMovement')}
        </button>
      )}
      {actionAim.selectedToken && actionAim.ownsSelected && actionAim.choices.length > 0 && (
        <MapActionButtons choices={actionAim.choices} onChoose={actionAim.choose} />
      )}
      {aim && (
        <MapActionConfirm
          aim={aim}
          range={actionAim.range}
          enabled={actionAim.enabled}
          pending={submit.isPending}
          onRetarget={actionAim.retarget}
          onConfirm={actionAim.confirm}
          onCancel={actionAim.cancel}
        />
      )}
      {dropping && <div className="map-drop-hint">{t('mapView.dropHint')}</div>}
      {map && isGm && tool.shape === 'zone_edit' && (
        <p className="map-edit-hint" role="status">
          {t('zones.editHint')}
        </p>
      )}
      {map && combat && (
        <p className="map-combat-hint" role="status">
          {selectedTokenId
            ? t('mapView.combatMoveTargetHint')
            : t(isGm ? 'mapView.combatMoveSelectHintGm' : 'mapView.combatMoveSelectHint')}
        </p>
      )}
      {renamed && renameAt && (
        <MapZoneRename
          name={renamed.name}
          label={t('zones.nameOnMap')}
          position={renameAt}
          onRename={rename}
          onCancel={() => {
            setRenaming(null);
          }}
        />
      )}
      {!map && (
        <div className="map-view-empty">
          <Icon name="map" size={40} />
          <p>{t('mapView.noMap')}</p>
        </div>
      )}
      {map && isGm && (
        <FogToolbar
          state={tool}
          onChange={chooseTool}
          hasFog={fog !== undefined}
          disabled={submit.isPending}
          onReset={(covered) => {
            submit.mutate({ intent: { kind: 'reset_fog', map_id: map.id, covered } });
          }}
        />
      )}
      {map && (
        <div className="map-toolbar" role="toolbar" aria-label={t('mapView.toolbar')}>
          <span className="map-title">{map.name}</span>
          <IconButton
            icon="fit"
            label={t('mapView.fit')}
            onClick={() => {
              scene?.fit();
            }}
          />
        </div>
      )}
      {(failure || submit.error) && (
        <div className="map-view-error">
          {failure && (
            <p role="alert" className="error-text">
              {t(`mapView.${failure}Failed`)}
            </p>
          )}
          <ErrorText error={submit.error} />
        </div>
      )}
    </div>
  );
}
