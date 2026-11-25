import type { useSubmitIntent } from '@/shared/game/useGame';
import type { TriggerDef } from '@/shared/ipc/client';
export type TriggerSubmit = ReturnType<typeof useSubmitIntent>;
export type TriggerUpdate = (patch: Partial<TriggerDef>) => void;
