import { useTranslation } from 'react-i18next';
import { useJournalEntry } from '@/shared/game/useGame';
import { useSelection } from '@/shared/state/selection';
import { Editor } from './JournalEntryEditor';
export { DRAFT_DEBOUNCE_MS } from './journalEditorTypes';

/** Center view of the selected or explicit journal entry. */
export function JournalEditor({ entryId }: { entryId?: string } = {}) {
  const { t } = useTranslation();
  const selectedJournalId = useSelection((s) => s.journalId);
  const journalId = entryId ?? selectedJournalId;
  const { data: entry, isPending } = useJournalEntry(journalId);
  if (!journalId || isPending) return null;
  if (!entry) return <p className="muted">{t('journal.missing')}</p>;
  return <Editor key={entry.id} entry={entry} />;
}
