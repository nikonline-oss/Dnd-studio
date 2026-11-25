import { useTranslation } from 'react-i18next';
import { useMutation } from '@tanstack/react-query';
import { ipc, type BoardLink, type BoardNodeDto, type MapDto } from '@/shared/ipc/client';
import { uuidv7 } from '@/shared/ipc/uuid';
import { useSelection } from '@/shared/state/selection';
import { useToast } from '@/shared/ui/Toast';
import { newBoardNodeRequest, type BoardSubmit } from './boardCommands';
import type { Point, Selected, Setter } from './boardTypes';

interface CreationOptions {
  boardId: string;
  submit: BoardSubmit;
  maps: MapDto[];
  nodes: BoardNodeDto[];
  spawnPoint: () => Point;
  setSelected: Setter<Selected>;
}

export function useBoardCreation({
  boardId,
  submit,
  maps,
  nodes,
  spawnPoint,
  setSelected,
}: CreationOptions) {
  const { t } = useTranslation();
  const importMap = useMutation({ mutationFn: ipc.assetImportMap });
  const openMap = useSelection((s) => s.openMap);
  const showToast = useToast((s) => s.show);
  const createNode = (content: BoardNodeDto['content'], width: number, height: number) => {
    const at = spawnPoint();
    const id = uuidv7();
    submit.mutate(newBoardNodeRequest(boardId, id, content, at, { w: width, h: height }), {
      onSuccess: () => {
        setSelected({ kind: 'node', id });
        if (content.type === 'trigger') useSelection.getState().openTrigger(content.id);
      },
    });
  };
  const onImportMap = () => {
    importMap.mutate(undefined, {
      onSuccess: (imported) => {
        if (!imported) return;
        const at = spawnPoint();
        submit.mutate(
          newBoardNodeRequest(
            boardId,
            uuidv7(),
            { type: 'link', target: { kind: 'map', id: imported.map_id } },
            at,
            { w: 220, h: 160 },
          ),
          {
            onSuccess: () => {
              openMap(imported.map_id);
            },
          },
        );
        if (imported.downscaled)
          showToast(
            t('maps.downscaled', {
              width: imported.source_width,
              height: imported.source_height,
            }),
          );
      },
    });
  };
  const onMap = () => {
    const id = uuidv7();
    submit.mutate(
      {
        intent: {
          kind: 'create_map',
          id,
          name: `${t('maps.newName')} ${maps.length + 1}`,
          background_asset_id: null,
          width: 4000,
          height: 3000,
          grid: { kind: 'square', cell_size: 70, offset_x: 0, offset_y: 0 },
          visible_to_players: false,
        },
      },
      {
        onSuccess: () => {
          const nodeId = uuidv7();
          const at = spawnPoint();
          submit.mutate(
            newBoardNodeRequest(
              boardId,
              nodeId,
              { type: 'link', target: { kind: 'map', id } },
              at,
              { w: 220, h: 160 },
            ),
            {
              onSuccess: () => {
                openMap(id);
              },
            },
          );
        },
      },
    );
  };
  const onNote = () => {
    createNode({ type: 'note', markdown: t('boards.newNote') }, 220, 120);
  };
  const onLink = (target: BoardLink) => {
    // A map link has room for the map's picture.
    if (target.kind === 'map') createNode({ type: 'link', target }, 220, 160);
    else createNode({ type: 'link', target }, 200, 64);
  };
  const onImage = (assetId: string) => {
    createNode({ type: 'image', asset_id: assetId }, 240, 180);
  };
  const onTrigger = (triggerId: string | null) => {
    if (triggerId !== null) {
      createNode({ type: 'trigger', id: triggerId }, 260, 150);
      return;
    }
    // A new trigger, placed at once; it is edited in its tab.
    const id = uuidv7();
    submit.mutate(
      {
        intent: {
          kind: 'create_trigger',
          id,
          definition: {
            name: t('triggers.newName'),
            enabled: false,
            once: false,
            map_ids: [
              ...new Set(
                nodes.flatMap((n) =>
                  n.content.type === 'link' && n.content.target.kind === 'map'
                    ? [n.content.target.id]
                    : [],
                ),
              ),
            ],
            event: { type: 'manual' },
            tokens: [],
            condition: null,
            steps: [
              {
                when: null,
                action: { type: 'chat', text: t('triggers.newText'), gm_only: true },
              },
            ],
          },
        },
      },
      {
        onSuccess: () => {
          createNode({ type: 'trigger', id }, 260, 150);
        },
      },
    );
  };
  return {
    onImportMap,
    onMap,
    onNote,
    onLink,
    onImage,
    onTrigger,
    isPending: importMap.isPending,
    error: importMap.error,
  };
}
