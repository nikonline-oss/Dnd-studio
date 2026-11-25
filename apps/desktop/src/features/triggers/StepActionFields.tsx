import type { SystemRulesDto, TriggerAction } from '@/shared/ipc/client';
import { useStepOptions } from './useStepOptions';
import { VisibilityActionFields } from './VisibilityActionFields';
import { TextActionFields } from './TextActionFields';
import { ConditionActionFields } from './ConditionActionFields';
import { AudioActionFields } from './AudioActionFields';
import { ResourceActionFields } from './ResourceActionFields';
import { EffectActionFields } from './EffectActionFields';
import { SpawnActionFields } from './SpawnActionFields';
import { PluginActionFields } from './PluginActionFields';

export function StepActionFields({
  action,
  rules,
  mapIds,
  onChange,
}: {
  action: TriggerAction;
  rules: SystemRulesDto | null;
  mapIds: string[];
  onChange: (action: TriggerAction) => void;
}) {
  const options = useStepOptions(action, mapIds);
  switch (action.type) {
    case 'reveal':
    case 'set_node_visibility':
      return <VisibilityActionFields action={action} onChange={onChange} />;
    case 'chat':
    case 'roll':
    case 'give_item':
    case 'start_combat':
      return <TextActionFields action={action} onChange={onChange} />;
    case 'add_condition':
    case 'remove_condition':
      return <ConditionActionFields action={action} onChange={onChange} rules={rules} />;
    case 'play_sound':
    case 'stop_sound':
    case 'play_sting':
      return <AudioActionFields action={action} onChange={onChange} sounds={options.sounds} />;
    case 'change_resource':
      return (
        <ResourceActionFields
          action={action}
          onChange={onChange}
          rules={rules}
          targetZones={options.targetZones}
          maps={options.maps}
        />
      );
    case 'apply_effect':
      return <EffectActionFields action={action} onChange={onChange} rules={rules} />;
    case 'spawn_tokens':
      return <SpawnActionFields action={action} onChange={onChange} />;
    case 'plugin_action':
      return <PluginActionFields action={action} onChange={onChange} rules={rules} />;
    default:
      return null;
  }
}
