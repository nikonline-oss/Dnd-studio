import type { SystemRulesDto, TriggerAction } from '@/shared/ipc/client';

export type ActionType = TriggerAction['type'];

export const ACTION_TYPES: ActionType[] = [
  'reveal',
  'set_node_visibility',
  'chat',
  'roll',
  'change_resource',
  'add_condition',
  'remove_condition',
  'give_item',
  'play_sound',
  'stop_sound',
  'play_sting',
  'spawn_tokens',
  'start_combat',
  'apply_effect',
  'plugin_action',
];

/** A fresh action of `type`, with the first sensible choices filled in. */
export function newAction(type: ActionType, rules: SystemRulesDto | null): TriggerAction {
  switch (type) {
    case 'plugin_action':
      return {
        type,
        action: rules?.mechanics?.actions?.find((a) => !a.interrupt)?.id ?? '',
        source: null,
        target: null,
        x: 0,
        y: 0,
      };
    case 'reveal':
      return { type, target: { kind: 'node', id: '' } };
    case 'set_node_visibility':
      return { type, node: '', visibility: 'players' };
    case 'chat':
      return { type, text: '', gm_only: false };
    case 'roll':
      return { type, dice: '1d20', label: '' };
    case 'change_resource':
      return {
        type,
        resource: rules?.resources[0]?.id ?? '',
        dice: '1d6',
        heal: false,
        target: { type: 'activator' },
        attack: null,
        manual: false,
      };
    case 'add_condition':
    case 'remove_condition':
      return { type, condition: rules?.conditions?.[0]?.id ?? '' };
    case 'give_item':
      return { type, name: '' };
    case 'play_sound':
      return { type, asset: '', volume: 80, looped: false };
    case 'stop_sound':
      return { type, asset: null };
    case 'play_sting':
      return { type, asset: '', volume: 80 };
    case 'spawn_tokens':
      return { type, character: '', count: 1, placement: { type: 'point', x: 0, y: 0 } };
    case 'start_combat':
      return { type };
    case 'apply_effect':
      return {
        type,
        label: '',
        condition: null,
        resource: null,
        dice: null,
        heal: false,
        duration: { type: 'rounds', rounds: 3 },
      };
  }
}

/** A form edits one branch while its parent retains the complete step and condition. */
export type StepAction<T extends ActionType> = Extract<TriggerAction, { type: T }>;

export interface ActionFieldsProps<T extends ActionType> {
  action: StepAction<T>;
  onChange: (action: StepAction<T>) => void;
}
export interface RuleActionFieldsProps<T extends ActionType> extends ActionFieldsProps<T> {
  rules: SystemRulesDto | null;
}
