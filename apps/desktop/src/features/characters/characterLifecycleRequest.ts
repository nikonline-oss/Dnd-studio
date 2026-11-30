import type { CharacterDto, Intent } from '@/shared/ipc/client';
import type { IntentRequest } from '@/shared/game/useGame';

type LifecycleIntent = Extract<
  Intent,
  {
    kind:
      | 'submit_character'
      | 'approve_character'
      | 'return_character'
      | 'archive_character'
      | 'delete_character';
  }
>;
export type CharacterLifecycleKind = LifecycleIntent['kind'];
export type CharacterTransitionIntent = Exclude<LifecycleIntent, { kind: 'delete_character' }>;

/** The same lifecycle envelope; callers own permissions, captured versions and callbacks. */
export function characterLifecycleRequest(
  character: Pick<CharacterDto, 'id' | 'version'>,
  kind: CharacterLifecycleKind,
): IntentRequest {
  return { intent: { kind, id: character.id }, expectedVersion: character.version };
}
