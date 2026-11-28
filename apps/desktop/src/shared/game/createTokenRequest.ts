import type { Intent } from '@/shared/ipc/client';
import type { IntentRequest } from './useGame';

type TokenDetails = Pick<
  Extract<Intent, { kind: 'create_token' }>,
  'id' | 'map_id' | 'character_id' | 'name' | 'x' | 'y'
>;

/** Shared creation defaults; callers own IDs, names, positions and success behavior. */
export function createTokenRequest(token: TokenDetails): IntentRequest {
  return {
    intent: {
      kind: 'create_token',
      id: token.id,
      map_id: token.map_id,
      character_id: token.character_id,
      asset_id: null,
      name: token.name,
      x: token.x,
      y: token.y,
      rotation: 0,
      scale: 1,
      layer: 'tokens',
      visible: true,
      disposition: 'neutral',
    },
  };
}
