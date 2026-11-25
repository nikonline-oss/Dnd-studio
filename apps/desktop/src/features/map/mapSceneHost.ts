import type { Application } from 'pixi.js';
import type { RefObject } from 'react';
import { logFrontend } from '@/shared/ipc/client';
import { MapScene, type ZoneEditCallbacks } from './MapScene';

export type MapSceneFailure = 'renderer' | 'images';
type SceneArguments = ConstructorParameters<typeof MapScene>;

/** Callback signatures come from the existing scene constructor. */
interface HostBindings {
  sendFog: RefObject<NonNullable<SceneArguments[2]>>;
  sendMove: RefObject<NonNullable<SceneArguments[3]>>;
  tokenClick: RefObject<NonNullable<SceneArguments[4]>>;
  sendZone: RefObject<NonNullable<SceneArguments[5]>>;
  zoneEdits: RefObject<Omit<ZoneEditCallbacks, 'onRename'>>;
  setScene: (scene: MapScene | null) => void;
  setFailure: (failure: MapSceneFailure) => void;
  setRenaming: (zoneId: string) => void;
}

/** Called by PixiHost's ready event, never during render. It owns only the scene cleanup. */
export function mountMapScene(
  app: Application,
  {
    sendFog,
    sendMove,
    tokenClick,
    sendZone,
    zoneEdits,
    setScene,
    setFailure,
    setRenaming,
  }: HostBindings,
): () => void {
  const created = new MapScene(
    app,
    (error) => {
      logFrontend('error', `map images failed to load: ${String(error)}`);
      setFailure('images');
    },
    (kind, shapes) => {
      sendFog.current(kind, shapes);
    },
    (move) => {
      sendMove.current(move);
    },
    (tokenId) => {
      tokenClick.current(tokenId);
    },
    (shape) => {
      sendZone.current(shape);
    },
    {
      onSelect: (zoneId) => {
        zoneEdits.current.onSelect(zoneId);
      },
      onEdit: (zone, edit) => {
        zoneEdits.current.onEdit(zone, edit);
      },
      // After the press: its mousedown would take the focus from the field again.
      onRename: (zoneId) => {
        window.setTimeout(() => {
          setRenaming(zoneId);
        }, 0);
      },
    },
  );
  setScene(created);
  return () => {
    setScene(null);
    created.destroy();
  };
}

export function mapRendererError(
  error: unknown,
  setFailure: (failure: MapSceneFailure) => void,
): void {
  logFrontend('error', `map renderer failed to start: ${String(error)}`);
  setFailure('renderer');
}
