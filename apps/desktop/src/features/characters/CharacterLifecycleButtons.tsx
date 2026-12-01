import type { CharacterDto } from '@/shared/ipc/client';
import type { useSubmitIntent } from '@/shared/game/useGame';
import { characterLifecycleRequest } from './characterLifecycleRequest';
import type { CharacterTransition } from './characterEditorTypes';

interface Props {
  character: CharacterDto;
  transitions: CharacterTransition[];
  submit: ReturnType<typeof useSubmitIntent>;
}

export function CharacterLifecycleButtons({ character, transitions, submit }: Props) {
  return (
    <div className="inline actions">
      {transitions
        .filter((tr) => tr.allowed)
        .map((tr) => (
          <button
            key={tr.intent.kind}
            type="button"
            disabled={submit.isPending}
            onClick={() => {
              submit.mutate(characterLifecycleRequest(character, tr.intent.kind));
            }}
          >
            {tr.label}
          </button>
        ))}
    </div>
  );
}
