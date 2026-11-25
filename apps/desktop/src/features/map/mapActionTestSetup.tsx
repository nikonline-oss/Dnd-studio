import { id, map, mountView, scene } from './mapViewTestSetup';
import { act, fireEvent, waitFor } from '@testing-library/react';
import { expect } from 'vitest';
import { MapView } from './MapView';
import { useSelection } from '@/shared/state/selection';
import type {
  ActionAvailability,
  CharacterDto,
  PluginAction,
  PluginDto,
  Role,
  Snapshot,
  TokenDto,
} from '@/shared/ipc/client';

export function action(patch: Partial<PluginAction> = {}): PluginAction {
  return {
    id: 'strike',
    label: 'Strike',
    feature: null,
    condition: 'true',
    range_cells: '2',
    distance_metric: 'euclidean',
    reaction_only: false,
    critical_if: null,
    critical_dice: null,
    radius_cells: null,
    attack_dice: null,
    hit: null,
    save_dice: null,
    save_dc: null,
    save_divisor: 2,
    damage_dice: '1',
    resource: 'hp',
    cost: null,
    visual: { color: '#ff6600', duration_ms: 1000 },
    ...patch,
  };
}
export function plugin(actions: PluginAction[]): PluginDto {
  return {
    id: 'system',
    version: '1.0.0',
    kind: 'system',
    name: 'System',
    license: 'MIT',
    attribution: null,
    archive_sha256: 'a'.repeat(64),
    system: {
      sheet_schema: {},
      sheet_layout: {},
      computed: {},
      initiative: '1',
      resources: [],
      health_thresholds: [75, 25, 0],
      rolls: [],
      features: [],
      mechanics: { actions },
    },
  };
}
export const hero: CharacterDto = {
  id: id(70),
  name: 'Hero',
  kind: 'pc',
  owner: id(99),
  status: 'active',
  sheet_json: '{}',
  version: 1,
};
export const source: TokenDto = {
  id: id(80),
  map_id: id(1),
  character_id: hero.id,
  asset_id: null,
  name: 'Hero',
  x: 560,
  y: 560,
  rotation: 0,
  scale: 1,
  layer: 'tokens',
  visible: true,
  version: 1,
};
export const target: TokenDto = {
  ...source,
  id: id(81),
  character_id: null,
  name: 'Target',
  x: 2800,
};
export const eligibility = (
  chosen: PluginAction,
  patch: Partial<ActionAvailability> = {},
): ActionAvailability => ({ id: chosen.id, enabled: true, reason: null, range_cells: 2, ...patch });

export function setupActions(
  options: { role?: Role; chosen?: PluginAction; extra?: Partial<Snapshot> } = {},
) {
  const chosen = options.chosen ?? action();
  useSelection.setState({ mapId: id(1), tokenId: source.id, inspect: 'token' });
  const f = mountView(
    <MapView />,
    [map(1, { visible_to_players: true }), map(2, { visible_to_players: true })],
    options.role ?? 'gm',
    [],
    {
      tokens: [source, target],
      characters: [hero],
      plugins: [plugin([chosen])],
      system_plugin: 'system',
      rules_view: { tokens: [{ token: source.id, actions: [eligibility(chosen)] }] },
      ...options.extra,
    },
  );
  const canvas = document.createElement('canvas');
  const root = document.querySelector('.map-view');
  if (!root) throw Error('missing map view');
  root.append(canvas);
  const pointer = (
    type: 'pointerdown' | 'pointermove',
    x: number,
    y: number,
    button = 0,
    node: Element = canvas,
  ) => {
    const event = new Event(type, { bubbles: true, cancelable: true });
    Object.assign(event, { clientX: x, clientY: y, button });
    fireEvent(node, event);
    return event;
  };
  const ready = async () => {
    await waitFor(() => {
      expect(scene.tokens.some((v) => v.token.id === source.id)).toBe(true);
    });
  };
  const update = (patch: Partial<Snapshot>) => {
    act(() => {
      f.replaceSnapshot({ ...f.snapshot(), ...patch });
    });
  };
  return { ...f, chosen, canvas, root, pointer, ready, update };
}
