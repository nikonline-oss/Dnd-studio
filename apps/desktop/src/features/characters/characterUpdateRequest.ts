import type { CharacterDto, Intent } from '@/shared/ipc/client';
import type { IntentRequest } from '@/shared/game/useGame';

type CharacterPatch = Partial<Omit<Extract<Intent, { kind: 'update_character' }>, 'kind' | 'id'>>;

/** Only the common update envelope; validation, serialization and guards stay with callers. */
export function characterUpdateRequest(
  character: Pick<CharacterDto, 'id' | 'version'>,
  patch: CharacterPatch,
): IntentRequest {
  return {
    intent: {
      kind: 'update_character',
      id: character.id,
      name: patch.name ?? null,
      sheet_json: patch.sheet_json ?? null,
    },
    expectedVersion: character.version,
  };
}
