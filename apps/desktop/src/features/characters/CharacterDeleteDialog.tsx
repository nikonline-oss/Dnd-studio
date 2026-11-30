import type { TFunction } from 'i18next';
import type { CharacterDto } from '@/shared/ipc/client';
import { characterLifecycleRequest } from './characterLifecycleRequest';
import type { CharacterListController } from './useCharacterListController';
import { Dialog } from '@/shared/ui/Dialog';
import { ErrorText } from '@/shared/ui/ErrorText';

type Props = Pick<CharacterListController, 'submit' | 'setDeleting'> & {
  deleting: CharacterDto;
  t: TFunction;
};

export function CharacterDeleteDialog({ deleting, submit, setDeleting, t }: Props) {
  return (
    <Dialog
      title={t('characters.delete')}
      closeLabel={t('common.cancel')}
      size="sm"
      dismissible={!submit.isPending}
      onClose={() => {
        setDeleting(null);
      }}
      footer={
        <>
          <button
            type="button"
            onClick={() => {
              setDeleting(null);
            }}
          >
            {t('common.cancel')}
          </button>
          <button
            type="button"
            className="btn-danger"
            disabled={submit.isPending}
            onClick={() => {
              submit.mutate(characterLifecycleRequest(deleting, 'delete_character'), {
                onSuccess: () => {
                  setDeleting(null);
                },
              });
            }}
          >
            {t('characters.delete')}
          </button>
        </>
      }
    >
      <p>{t('characters.deleteConfirm', { name: deleting.name })}</p>
      <ErrorText error={submit.error} />
    </Dialog>
  );
}
