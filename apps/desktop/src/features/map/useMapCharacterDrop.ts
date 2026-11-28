import { useState, type DragEvent, type DragEventHandler } from 'react';
import type { MapDto, Snapshot } from '@/shared/ipc/client';
import type { useSubmitIntent } from '@/shared/game/useGame';
import { createTokenRequest } from '@/shared/game/createTokenRequest';
import { CHARACTER_DRAG_TYPE } from '@/shared/dragTypes';
import { uuidv7 } from '@/shared/ipc/uuid';
import type { MapScene } from './MapScene';
import { snapToGrid, tokenPosition } from './tokenMath';

interface Context {
  isGm: boolean;
  map: MapDto | undefined;
  scene: Pick<MapScene, 'canvasToMap'> | null;
  snapshot: Pick<Snapshot, 'characters'> | undefined;
  submit: ReturnType<typeof useSubmitIntent>;
}

export function useMapCharacterDrop({ isGm, map, scene, snapshot, submit }: Context) {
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
    submit.mutate(
      createTokenRequest({
        id: uuidv7(),
        map_id: map.id,
        character_id: character.id,
        name: character.name,
        x,
        y,
      }),
    );
  };

  const onDragOver: DragEventHandler<HTMLDivElement> = (e) => {
    if (!accepts(e)) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = 'copy';
    setDropping(true);
  };
  const onDragLeave: DragEventHandler<HTMLDivElement> = (e) => {
    // Leaving for a child (toolbar, canvas) is not leaving the map.
    if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setDropping(false);
  };
  const onDrop: DragEventHandler<HTMLDivElement> = (e) => {
    setDropping(false);
    if (!accepts(e)) return;
    e.preventDefault();
    dropCharacter(e);
  };
  return { dropping, onDragOver, onDragLeave, onDrop };
}
