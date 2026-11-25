import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { AssetDto, BoardEdgeDto, BoardNodeDto, MapDto } from '@/shared/ipc/client';
import { useSelection } from '@/shared/state/selection';
import type { MenuItem } from '@/shared/ui/Menu';
import type { BoardCommands } from './boardCommands';
import { openBoardLink } from './boardNavigation';
import type { BoardContext, EdgeRename, MapRename, Selected, Setter } from './boardTypes';

interface MenuOptions {
  nodes: BoardNodeDto[];
  edges: BoardEdgeDto[];
  maps: MapDto[];
  assets: AssetDto[];
  isGm: boolean;
  commands: BoardCommands;
  setEditing: Setter<string | null>;
  setSelected: Setter<Selected>;
  setConnecting: Setter<boolean>;
}

export function useBoardMenus({
  nodes,
  edges,
  maps,
  assets,
  isGm,
  commands,
  setEditing,
  setSelected,
  setConnecting,
}: MenuOptions) {
  const { t } = useTranslation();
  const { setNodeVisibility, updateEdge } = commands;
  const [context, setContext] = useState<BoardContext | null>(null);
  const [remove, setRemove] = useState<Selected>(null);
  const [edgeRename, setEdgeRename] = useState<EdgeRename | null>(null);
  const [mapRename, setMapRename] = useState<MapRename | null>(null);

  const menuItems: MenuItem[] = [];
  const contextNode = nodes.find((node) => node.id === context?.nodeId);
  const contextEdge = edges.find((edge) => edge.id === context?.edgeId);
  if (contextNode) {
    const node = contextNode;
    const content = node.content;
    if (content.type === 'link')
      menuItems.push({
        label: t('boards.open', { defaultValue: 'Open' }),
        onSelect: () => {
          openBoardLink(content.target, useSelection.getState());
        },
      });
    if (content.type === 'image') {
      const asset = assets.find((a) => a.id === content.asset_id);
      if (asset)
        menuItems.push({
          label: t('boards.open', { defaultValue: 'Open' }),
          onSelect: () => {
            useSelection.getState().openMedia('images', asset.folder_id ?? null, asset.id);
          },
        });
    }
    if (content.type === 'trigger')
      menuItems.push({
        label: t('boards.openTrigger'),
        onSelect: () => {
          useSelection.getState().openTrigger(content.id);
        },
      });
    if (isGm) {
      if (content.type === 'note')
        menuItems.push({
          label: t('boards.editNote'),
          onSelect: () => {
            setEditing(node.id);
          },
        });
      if (content.type === 'link' && content.target.kind === 'map') {
        const map = maps.find((m) => m.id === content.target.id);
        if (map)
          menuItems.push({
            label: t('maps.rename'),
            onSelect: () => {
              setMapRename({ id: map.id, name: map.name, version: map.version });
            },
          });
      }
      if (content.type !== 'trigger')
        menuItems.push({
          label: t(node.visibility === 'players' ? 'boards.hidePlayers' : 'boards.showPlayers', {
            defaultValue: node.visibility === 'players' ? 'Hide from players' : 'Show to players',
          }),
          onSelect: () => {
            setNodeVisibility(node, node.visibility === 'players' ? 'gm' : 'players');
          },
        });
      menuItems.push(
        {
          label: t('boards.connect'),
          onSelect: () => {
            setSelected({ kind: 'node', id: node.id });
            setConnecting(true);
          },
        },
        {
          label:
            content.type === 'link' && content.target.kind === 'map'
              ? t('boards.deleteMapEverywhere', {
                  defaultValue: 'Delete map everywhere, including its tokens and other board links',
                })
              : t('boards.deleteCard'),
          onSelect: () => {
            setRemove({ kind: 'node', id: node.id });
          },
        },
      );
    }
  }
  if (contextEdge && isGm) {
    const edge = contextEdge;
    menuItems.push({
      label: t('boards.lineLabel'),
      onSelect: () => {
        setEdgeRename({ edge, label: edge.label });
      },
    });
    menuItems.push(
      {
        label: t('boards.arrow'),
        onSelect: () => {
          updateEdge(edge, { directed: !edge.directed });
        },
      },
      {
        label: t(edge.visibility === 'players' ? 'boards.hidePlayers' : 'boards.showPlayers', {
          defaultValue: edge.visibility === 'players' ? 'Hide from players' : 'Show to players',
        }),
        onSelect: () => {
          updateEdge(edge, { visibility: edge.visibility === 'players' ? 'gm' : 'players' });
        },
      },
      {
        label: t('boards.deleteLine'),
        onSelect: () => {
          setRemove({ kind: 'edge', id: edge.id });
        },
      },
    );
  }

  return {
    context,
    setContext,
    contextNode,
    contextEdge,
    menuItems,
    remove,
    setRemove,
    edgeRename,
    setEdgeRename,
    mapRename,
    setMapRename,
  };
}

export type BoardMenus = ReturnType<typeof useBoardMenus>;
