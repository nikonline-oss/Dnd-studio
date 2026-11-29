import type { TFunction } from 'i18next';
import type { MapDto } from '@/shared/ipc/client';
import { uuidv7 } from '@/shared/ipc/uuid';
import { ErrorText } from '@/shared/ui/ErrorText';
import { Icon } from '@/shared/ui/Icon';
import type { InitiativeCommands, InitiativeSubmit } from './initiativeCommands';

interface Props {
  map: Pick<MapDto, 'id'>;
  count: number;
  commands: Pick<InitiativeCommands, 'sequence' | 'addAll'>;
  submit: Pick<InitiativeSubmit, 'mutateAsync' | 'isPending' | 'error'>;
  t: TFunction;
}
export function InitiativeStart({ map, count, commands, submit, t }: Props) {
  const { sequence, addAll } = commands;
  return (
    <div className="initiative-empty">
      <p className="muted">{t('initiative.startHint', { count })}</p>
      <button
        type="button"
        className="btn-primary with-text"
        disabled={submit.isPending}
        onClick={() => {
          const id = uuidv7();
          sequence([
            () => submit.mutateAsync({ intent: { kind: 'start_combat', id, map_id: map.id } }),
            ...addAll(id, []),
          ]);
        }}
      >
        <Icon name="dice" />
        {t('initiative.start')}
      </button>
      <ErrorText error={submit.error} />
    </div>
  );
}
