import type { TFunction } from 'i18next';
import type { JournalEntryDto } from '@/shared/ipc/client';
import type { useSubmitIntent } from '@/shared/game/useGame';
import type { useSelection } from '@/shared/state/selection';
import type { JournalMetadataPatch } from './journalEditorTypes';
interface Props {
  entry: JournalEntryDto;
  update: (patch: JournalMetadataPatch) => void;
  submit: Pick<ReturnType<typeof useSubmitIntent>, 'mutate'>;
  closeTab: ReturnType<typeof useSelection.getState>['closeTab'];
  t: TFunction;
}
export function JournalActions({ entry, update, submit, closeTab, t }: Props) {
  return (
    <div className="inline actions">
      <select
        aria-label={t('journal.visibilityLabel')}
        value={entry.visibility}
        onChange={(e) => {
          update({ visibility: e.target.value === 'players' ? 'players' : 'gm' });
        }}
      >
        <option value="gm">{t('journal.visibility.gm')}</option>
        <option value="players">{t('journal.visibility.players')}</option>
      </select>
      <label className="inline">
        <input
          type="checkbox"
          checked={entry.players_can_edit}
          disabled={entry.visibility !== 'players'}
          onChange={(e) => {
            update({ players_can_edit: e.target.checked });
          }}
        />
        {t('journal.playersCanEdit')}
      </label>
      <button
        type="button"
        onClick={() => {
          submit.mutate({
            intent: { kind: 'delete_journal_entry', id: entry.id },
            expectedVersion: entry.version,
          });
          closeTab({ kind: 'journal', id: entry.id });
        }}
      >
        {t('journal.delete')}
      </button>
    </div>
  );
}
