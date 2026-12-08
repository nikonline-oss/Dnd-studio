import type { CharacterDto } from '@/shared/ipc/client';
import type { CharacterTransitionIntent } from './characterLifecycleRequest';

export interface CharacterSheetProps {
  character: CharacterDto;
  canEdit: boolean;
}

/** The sheet body, which also appears in a tab; `inTab` keeps the compact layout there. */
export interface CharacterSheetBodyProps extends CharacterSheetProps {
  inTab: boolean;
}

export interface CharacterTransition {
  label: string;
  intent: CharacterTransitionIntent;
  allowed: boolean;
}
