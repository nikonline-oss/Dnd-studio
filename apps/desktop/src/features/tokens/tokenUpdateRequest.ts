import type { Intent, TokenDto } from '@/shared/ipc/client';
import type { IntentRequest } from '@/shared/game/useGame';

type TokenUpdate = Extract<Intent, { kind: 'update_token' }>;
export type TokenUpdatePatch = Partial<Omit<TokenUpdate, 'kind' | 'id'>>;

/** Common nullable fields; callers own validation and the entity/version snapshot. */
export function tokenUpdateRequest(
  token: Pick<TokenDto, 'id' | 'version'>,
  changes: TokenUpdatePatch,
): IntentRequest {
  return {
    intent: {
      kind: 'update_token',
      id: token.id,
      name: changes.name ?? null,
      rotation: changes.rotation ?? null,
      scale: changes.scale ?? null,
      layer: changes.layer ?? null,
      visible: changes.visible ?? null,
      disposition: changes.disposition ?? null,
      ...(changes.inspector === undefined ? {} : { inspector: changes.inspector }),
    },
    expectedVersion: token.version,
  };
}
