import type { CharacterDto } from '@/shared/ipc/client';
import type { CharacterTransitionIntent } from './characterLifecycleRequest';

export interface CharacterSheetProps {
  character: CharacterDto;
  canEdit: boolean;
}

export interface CharacterTransition {
  label: string;
  intent: CharacterTransitionIntent;
  allowed: boolean;
}
