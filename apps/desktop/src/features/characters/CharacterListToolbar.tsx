import type { TFunction } from 'i18next';
import type { CharacterListController } from './useCharacterListController';
import { IconButton } from '@/shared/ui/IconButton';

type Props = Pick<CharacterListController, 'isGm' | 'submit' | 'create'> & { t: TFunction };

export function CharacterListToolbar({ isGm, submit, create, t }: Props) {
  return (
    <>
      <IconButton
        icon="user"
        label={t('characters.addPc')}
        disabled={submit.isPending}
        onClick={() => {
          create('pc');
        }}
      />
      {isGm && (
        <IconButton
          icon="plus"
          label={t('characters.addNpc')}
          disabled={submit.isPending}
          onClick={() => {
            create('npc');
          }}
        />
      )}
    </>
  );
}
