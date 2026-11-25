import { useState } from 'react';
import { render } from '@testing-library/react';
import { StepEditor } from './StepEditor';
import type {
  AssetDto,
  Snapshot,
  SystemRulesDto,
  TriggerAction,
  TriggerStep,
} from '@/shared/ipc/client';

const asset = (id: string, name: string, usage: AssetDto['usage'] = 'audio'): AssetDto => ({
  id,
  original_name: name,
  usage,
  sha256: id.repeat(64),
  mime: 'audio/ogg',
  size_bytes: 1,
  width: 0,
  height: 0,
  display_sha256: null,
  thumbnail_sha256: '',
  tiles: [],
  version: 1,
});
export const stepSnapshot: Snapshot = {
  seq: 1,
  campaign: { name: 'C', description: '', version: 1 },
  maps: [],
  tokens: [],
  characters: [],
  users: [],
  journal: [],
  journal_folders: [],
  plugins: [],
  system_plugin: null,
  boards: [],
  board_nodes: [],
  board_edges: [],
  triggers: [],
  fog: [],
  combats: [],
  combatants: [],
  chat: [],
  assets: [asset('z', 'Zulu'), asset('a', 'Alpha'), asset('i', 'Image', 'token')],
  zones: ['outside', 'chosen', 'bound'].map((id) => ({
    id,
    map_id: id === 'bound' ? 'map-a' : 'map-b',
    name: id,
    color: 0,
    label: null,
    shape: { type: 'rect', x: 0, y: 0, width: 16, height: 16 },
    version: 1,
  })),
};
export const stepRules: SystemRulesDto = {
  sheet_schema: {},
  sheet_layout: {},
  computed: {},
  initiative: '1d20',
  health_thresholds: [],
  rolls: [],
  resources: [
    { id: 'hp', label: 'Health', value: '@hp.current', max: '@hp.max' },
    { id: 'mp', label: 'Mana', value: '@mp.current', max: '@mp.max' },
  ],
  conditions: [
    { id: 'stunned', label: 'Stunned' },
    { id: 'prone', label: 'Prone' },
  ],
};
export function setupStep(action: TriggerAction, rules: SystemRulesDto | null = stepRules) {
  const changes: TriggerStep[] = [];
  function Harness() {
    const [step, setStep] = useState<TriggerStep>({ action, when: '@roll > 1' });
    return (
      <ol>
        <StepEditor
          step={step}
          index={0}
          count={1}
          rules={rules}
          mapIds={['map-a']}
          onChange={(next) => {
            changes.push(next);
            setStep(next);
          }}
          onMove={() => {}}
          onRemove={() => {}}
        />
      </ol>
    );
  }
  render(<Harness />);
  return { changes, last: () => changes.at(-1) };
}
