import type { TFunction } from 'i18next';
import type { useSubmitIntent } from '@/shared/game/useGame';
import type { BoardListTarget as Target } from './boardListTypes';
import type { BoardListController } from './useBoardListController';

interface Props {
  deleting: Target;
  controller: BoardListController;
  submit: Pick<ReturnType<typeof useSubmitIntent>, 'isPending'>;
  t: TFunction;
}
export function BoardListDelete({ deleting, controller, submit, t }: Props) {
  const { setDeleting, confirmDelete } = controller;
  return (
    <div
      className="board-nav-confirm"
      role="alertdialog"
      aria-label={t(deleting.kind === 'board' ? 'boards.delete' : 'maps.delete')}
    >
      <p>
        {t(deleting.kind === 'map' ? 'boards.confirmDeleteMap' : 'boards.confirmDeleteBoard', {
          name: deleting.item.name,
          defaultValue:
            deleting.kind === 'map'
              ? 'Delete map “{{name}}” and its contents from the campaign?'
              : 'Delete board “{{name}}” and its contents?',
        })}
      </p>
      <button
        type="button"
        onClick={() => {
          setDeleting(null);
        }}
      >
        {t('boards.cancel', { defaultValue: 'Cancel' })}
      </button>
      <button
        type="button"
        disabled={submit.isPending}
        onClick={() => {
          confirmDelete(deleting);
        }}
      >
        {t('common.confirmDelete')}
      </button>
    </div>
  );
}
